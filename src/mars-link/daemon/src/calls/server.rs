use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use mars_link_core::lock;
use tokio::sync::oneshot;
use tokio::sync::watch;
use zbus::fdo;
use zbus::interface;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Str;

use super::Event;
use super::Events;
use super::Reply;
use super::Wish;
use super::book_reads::Dict;
use super::book_reads::Picked;
use super::book_reads::call_row;
use super::book_reads::person_row;
use super::book_reads::phone_dict;
use super::held::View;
use super::moving::tones_valid;
use super::words;
use crate::phone_book::PhoneBook;

pub(super) const BUS_NAME: &str = "org.mars.Inbox.Phone";
pub(super) const OBJECT_PATH: &str = "/org/mars/Inbox";
const CONNECTED: &str = "connected";
const BUSY: &str = "Calls have stopped";
const ONLY_ON_PHONE: &str = "Answer on your phone";
pub(super) const NOT_HERE: &str = "This call is not on this laptop";

pub(super) struct Phone {
    view: Arc<Mutex<View>>,
    wishes: Events,
    book: PhoneBook,
    picked: watch::Receiver<Option<Picked>>,
}

impl Phone {
    pub(super) fn new(
        view: Arc<Mutex<View>>,
        wishes: Events,
        book: PhoneBook,
        picked: watch::Receiver<Option<Picked>>,
    ) -> Self {
        Self {
            view,
            wishes,
            book,
            picked,
        }
    }
}

impl Phone {
    pub(super) fn shows_call(&self) -> bool {
        lock(&self.view).call.is_some()
    }

    pub(super) fn want_picture(&self) {
        let view = lock(&self.view).clone();
        if let Some(call) = view.call {
            self.book
                .want_caller_picture(&view.device, &call.number, &call.name);
        }
    }

    fn queue(&self, wish: Wish) -> fdo::Result<()> {
        self.wishes
            .send(Event::Wish(wish))
            .map_err(|_| fdo::Error::Failed(BUSY.to_owned()))
    }

    async fn place(&self, number: String, sim: String) -> fdo::Result<()> {
        let busy = {
            let view = lock(&self.view);
            view.own.here.is_some() || view.own.errand.is_some()
        };
        if busy {
            return Err(fdo::Error::Failed(words::UNDER_WAY.to_owned()));
        }
        let (reply, started) = oneshot::channel();
        self.queue(Wish::Dial { number, sim, reply })?;
        started
            .await
            .map_err(|_| fdo::Error::Failed(BUSY.to_owned()))?
            .map_err(fdo::Error::Failed)
    }

    fn here_only(&self) -> fdo::Result<()> {
        if lock(&self.view).own.here.is_none() {
            return Err(fdo::Error::Failed(NOT_HERE.to_owned()));
        }
        Ok(())
    }

    fn picture_path(&self, device: &str, hash: Option<&str>) -> Option<PathBuf> {
        self.book.picture_path(device, hash?)
    }

    async fn asked(&self, wish: impl FnOnce(Reply) -> Wish) -> fdo::Result<()> {
        let (reply, done) = oneshot::channel();
        self.queue(wish(reply))?;
        done.await
            .map_err(|_| fdo::Error::Failed(BUSY.to_owned()))?
            .map_err(fdo::Error::Failed)
    }
}

#[interface(name = "org.mars.Inbox1")]
impl Phone {
    async fn answer(&self) -> fdo::Result<()> {
        let own = lock(&self.view).own;
        if own.answering() {
            return Err(fdo::Error::Failed(words::TAKING.to_owned()));
        }
        if !own.offers.answer {
            return Err(fdo::Error::Failed(ONLY_ON_PHONE.to_owned()));
        }
        let (reply, answered) = oneshot::channel();
        self.queue(Wish::Answer(reply))?;
        answered
            .await
            .map_err(|_| fdo::Error::Failed(words::NO_LINK_NOTE.to_owned()))?
            .map_err(fdo::Error::Failed)
    }

    fn hang_up(&self) -> fdo::Result<()> {
        if lock(&self.view).own.answering() {
            return Err(fdo::Error::Failed(words::TAKING.to_owned()));
        }
        self.queue(Wish::HangUp)
    }

    async fn dial(&self, number: String, sim: String) -> fdo::Result<()> {
        self.place(number, sim).await
    }

    fn close(&self) -> fdo::Result<()> {
        self.queue(Wish::Close)
    }

    fn mute(&self, on: bool) -> fdo::Result<()> {
        if lock(&self.view).own.here.is_none() {
            return Err(fdo::Error::Failed(NOT_HERE.to_owned()));
        }
        self.queue(Wish::Mute(on))
    }

    async fn send_tones(&self, tones: String) -> fdo::Result<()> {
        if !tones_valid(&tones) {
            return Err(fdo::Error::InvalidArgs(words::NOT_TONES.to_owned()));
        }
        self.here_only()?;
        self.asked(|reply| Wish::Tones { tones, reply }).await
    }

    async fn sound_to_phone(&self) -> fdo::Result<()> {
        self.here_only()?;
        self.asked(Wish::ToPhone).await
    }

    async fn sound_here(&self) -> fdo::Result<()> {
        if !lock(&self.view).own.offers.bring {
            return Err(fdo::Error::Failed(words::CANT_BRING.to_owned()));
        }
        self.asked(Wish::Bring).await
    }

    fn recent_calls(&self, limit: u32) -> Vec<Dict> {
        let Some(device) = self.book.shown() else {
            return Vec::new();
        };
        let sims = Picked::sims_of(self.picked.borrow().as_ref(), &device).sims;
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        self.book
            .recent_calls(&device, limit)
            .into_iter()
            .map(|call| {
                let path = self.picture_path(&device, call.picture.as_deref());
                call_row(call, &sims, path.as_deref())
            })
            .collect()
    }

    fn phone_book(&self) -> Vec<Dict> {
        let Some(device) = self.book.shown() else {
            return Vec::new();
        };
        self.book
            .people(&device)
            .into_iter()
            .map(|person| {
                let path = self.picture_path(&device, person.picture.as_deref());
                person_row(person, path.as_deref())
            })
            .collect()
    }

    fn contact_picture(&self, id: &str) -> String {
        self.book
            .shown()
            .and_then(|device| self.book.picture(&device, id))
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn name_for(&self, number: &str) -> String {
        self.book
            .shown()
            .and_then(|device| self.book.name_for(&device, number))
            .unwrap_or_default()
    }

    fn calls_seen(&self) {
        if let Some(device) = self.book.shown() {
            self.book.calls_seen(&device);
        }
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn state(&self) -> String {
        CONNECTED.to_owned()
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn unread(&self) -> u32 {
        0
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn chats(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn account(&self) -> String {
        lock(&self.view).account.clone()
    }

    #[zbus(property)]
    fn call(&self) -> HashMap<String, OwnedValue> {
        let view = lock(&self.view).clone();
        let mut told = view.dict();
        let picture = view.call.and_then(|call| {
            self.book
                .caller_picture(&view.device, &call.number, &call.name)
        });
        if let Some(path) = picture {
            let path = Str::from(path.to_string_lossy().into_owned());
            told.insert("picture".to_owned(), path.into());
        }
        told
    }

    #[zbus(property)]
    fn phone(&self) -> Dict {
        let Some(device) = self.book.shown() else {
            return Dict::new();
        };
        let Some(state) = self.book.state(&device) else {
            return Dict::new();
        };
        let sims = Picked::sims_of(self.picked.borrow().as_ref(), &device);
        phone_dict(&device, &sims, &state)
    }
}
