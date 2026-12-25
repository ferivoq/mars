mod book;
mod books;
mod numbers;
mod pages;
mod pictures;
mod reads;
mod saver;

use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use mars_link_core::DeviceView;
use mars_link_core::NodeHandle;
use mars_link_core::lock;
use mars_link_proto::PublicKey;
use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::sync::watch;

#[cfg(test)]
pub(crate) use self::book::CallKind;
use self::book::Moved;
#[cfg(test)]
pub(crate) use self::book::Need;
pub(crate) use self::book::Number;
pub(crate) use self::book::Person;
use self::books::Books;
use self::books::Seen;
use self::pages::CallsPage;
use self::pages::PeoplePage;
use self::pages::PictureTold;
use self::pictures::ANSWER_LIMIT;
use self::pictures::Wanted;
use self::pictures::checked_jpeg;
pub(crate) use self::reads::BookState;
pub(crate) use self::reads::RecentCall;
#[cfg(test)]
pub(crate) use self::reads::Stamps;
use self::saver::Disk;
use self::saver::Save;
use crate::devices::Devices;
use crate::packet::CALL_HISTORY;
use crate::packet::CALL_HISTORY_ASK;
use crate::packet::CONTACTS;
use crate::packet::CONTACTS_ASK;
use crate::packet::CONTACTS_PICTURE;
use crate::packet::CONTACTS_PICTURE_ASK;
use crate::packet::Packet;

enum Told {
    People,
    Picture,
    Calls,
}

impl Told {
    fn of(kind: &str) -> Option<Self> {
        Some(match kind {
            CONTACTS => Self::People,
            CONTACTS_PICTURE => Self::Picture,
            CALL_HISTORY => Self::Calls,
            _ => return None,
        })
    }
}

#[derive(Clone)]
pub(crate) struct PhoneBook {
    books: Arc<Mutex<Books>>,
    disk: Disk,
    saves: mpsc::UnboundedSender<Save>,
    changes: Arc<watch::Sender<u64>>,
    node: NodeHandle,
    pruned: Arc<AtomicBool>,
}

impl PhoneBook {
    pub(crate) fn start(node: NodeHandle, devices: &Devices, state_dir: &Path) -> Self {
        let disk = Disk::new(state_dir);
        let books = Arc::new(Mutex::new(Books::new(disk.load(), now_ms())));
        let changes = Arc::new(watch::Sender::new(0));
        let (saves, saving) = mpsc::unbounded_channel();
        tokio::spawn(saver::run(
            disk.clone(),
            Arc::clone(&books),
            Arc::clone(&changes),
            saving,
        ));
        let book = Self {
            books,
            disk,
            saves,
            changes,
            node,
            pruned: Arc::new(AtomicBool::new(false)),
        };
        let forgetting = book.clone();
        devices.on_forget(move |device| forgetting.forget(device));
        book
    }

    pub(crate) fn handles(kind: &str) -> bool {
        Told::of(kind).is_some()
    }

    pub(crate) fn on_packet(&self, peer: PublicKey, kind: &str, body: Value) {
        let device = peer.to_string();
        match Told::of(kind) {
            Some(Told::People) => {
                let Some(page) = PeoplePage::read(body) else {
                    log::debug!("{peer} sent contacts that don't read");
                    return;
                };
                let settled = !page.more && page.needs.is_none();
                let moved = lock(&self.books).people_told(&device, page);
                self.moved(&device, moved);
                if settled {
                    self.save(Save::Sweep(device));
                }
            }
            Some(Told::Calls) => {
                let Some(page) = CallsPage::read(body) else {
                    log::debug!("{peer} sent a call history that doesn't read");
                    return;
                };
                let moved = lock(&self.books).calls_told(&device, page);
                self.moved(&device, moved);
            }
            Some(Told::Picture) => self.picture_told(peer, &body),
            None => {}
        }
    }

    pub(crate) fn on_linked(&self, peer: PublicKey) {
        let device = peer.to_string();
        let (turned, people_since) = {
            let mut books = lock(&self.books);
            let turned = books.linked_now(&device, now_ms());
            let since = books.device(&device).map_or(0, |book| book.people_upto_ms);
            (turned, since)
        };
        if turned {
            self.save(Save::Book(device));
            self.changed();
        }
        self.send(peer, CONTACTS_ASK, json!({ "since": people_since }));
        self.send(peer, CALL_HISTORY_ASK, json!({}));
    }

    pub(crate) fn devices_changed(&self, views: &[DeviceView]) {
        let seen: Vec<Seen> = views
            .iter()
            .map(|view| Seen {
                key: view.key.clone(),
                name: view.name.clone(),
                linked: view.is_linked(),
            })
            .collect();
        let linking = lock(&self.books).linking(&seen, now_ms());
        for device in linking.unpaired {
            self.save(Save::Forget(device));
        }
        for device in linking.turned {
            self.save(Save::Book(device));
        }
        if !self.pruned.swap(true, Ordering::Relaxed) {
            self.save(Save::Prune(seen.into_iter().map(|seen| seen.key).collect()));
        }
        if linking.moved {
            self.changed();
        }
    }

    pub(crate) fn shown(&self) -> Option<String> {
        lock(&self.books).shown().map(str::to_owned)
    }

    pub(crate) fn picture_path(&self, device: &str, hash: &str) -> Option<PathBuf> {
        let path = self.disk.pictures.path(device, hash);
        path.is_file().then_some(path)
    }

    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub(crate) fn state(&self, device: &str) -> Option<BookState> {
        lock(&self.books).state(device)
    }

    pub(crate) fn recent_calls(&self, device: &str, limit: usize) -> Vec<RecentCall> {
        lock(&self.books).recent_calls(device, limit)
    }

    pub(crate) fn people(&self, device: &str) -> Vec<Person> {
        lock(&self.books).people(device)
    }

    pub(crate) fn name_for(&self, device: &str, number: &str) -> Option<String> {
        lock(&self.books).name_for(device, number)
    }

    pub(crate) fn caller_picture(&self, device: &str, number: &str, name: &str) -> Option<PathBuf> {
        let caller = lock(&self.books).caller(device, number, name)?;
        self.picture_path(device, &caller.picture?)
    }

    pub(crate) fn want_caller_picture(&self, device: &str, number: &str, name: &str) {
        let caller = lock(&self.books).caller(device, number, name);
        if let Some(caller) = caller {
            self.picture(device, &caller.id);
        }
    }

    pub(crate) fn picture(&self, device: &str, id: &str) -> Option<PathBuf> {
        let hash = lock(&self.books).picture_hash(device, id)?;
        if let Some(path) = self.picture_path(device, &hash) {
            return Some(path);
        }
        let wanted = Wanted {
            id: id.to_owned(),
            hash,
        };
        let ask = lock(&self.books).ask_picture(device, wanted, Instant::now());
        if let (Some(ask), Ok(peer)) = (ask, device.parse::<PublicKey>()) {
            self.ask_picture(peer, &ask);
        }
        None
    }

    pub(crate) fn calls_seen(&self, device: &str) {
        let Some(moved) = lock(&self.books).seen(device, now_ms()) else {
            return;
        };
        self.save(Save::Book(device.to_owned()));
        if moved {
            self.changed();
        }
    }

    fn forget(&self, device: &str) {
        if lock(&self.books).forget(device) {
            self.changed();
        }
        self.save(Save::Forget(device.to_owned()));
    }

    fn picture_told(&self, peer: PublicKey, body: &Value) {
        let Some(told) = PictureTold::read(body) else {
            log::debug!("{peer} sent a contact picture that doesn't read");
            return;
        };
        let device = peer.to_string();
        let answered = lock(&self.books).picture_answered(&device, &told.hash, Instant::now());
        if !answered.taken {
            log::debug!("{peer} sent a contact picture that was not asked for");
        } else if let Some(jpeg) = told.jpeg.as_deref() {
            match checked_jpeg(jpeg, &told.hash) {
                Some(jpeg) => self.save(Save::Picture {
                    device,
                    hash: told.hash,
                    jpeg,
                }),
                None => log::debug!("a contact picture from {peer} doesn't match what was told"),
            }
        }
        if let Some(next) = answered.next {
            self.ask_picture(peer, &next);
        }
    }

    fn picture_overdue(&self, peer: PublicKey) {
        let next = lock(&self.books).picture_overdue(&peer.to_string(), Instant::now());
        if let Some(next) = next {
            self.ask_picture(peer, &next);
        }
    }

    fn moved(&self, device: &str, moved: Moved) {
        if moved.any() {
            self.save(Save::Book(device.to_owned()));
            self.changed();
        }
    }

    fn ask_picture(&self, peer: PublicKey, ask: &Wanted) {
        self.send(
            peer,
            CONTACTS_PICTURE_ASK,
            json!({ "id": ask.id, "picture": ask.hash }),
        );
        let book = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(ANSWER_LIMIT).await;
            book.picture_overdue(peer);
        });
    }

    fn save(&self, save: Save) {
        if self.saves.send(save).is_err() {
            log::debug!("the phone book was not saved: its writer stopped");
        }
    }

    fn changed(&self) {
        self.changes.send_modify(|generation| *generation += 1);
    }

    fn send(&self, peer: PublicKey, kind: &'static str, body: Value) {
        let node = self.node.clone();
        tokio::spawn(async move {
            let packet = Packet::new(kind, body);
            if node.send(peer, packet.to_bytes()).await.is_err() {
                log::debug!("{kind} was not sent: mars-link is stopping");
            }
        });
    }
}

fn now_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
