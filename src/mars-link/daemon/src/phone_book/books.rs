use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Instant;

use super::book::DeviceBook;
use super::book::Moved;
use super::book::Person;
use super::pages::CallsPage;
use super::pages::PeoplePage;
use super::pictures::Answered;
use super::pictures::PictureAsks;
use super::pictures::Wanted;
use super::reads;
use super::reads::BookState;
use super::reads::RecentCall;
use super::reads::Stamps;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) linked: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Linking {
    pub(crate) moved: bool,
    pub(crate) turned: Vec<String>,
    pub(crate) unpaired: Vec<String>,
}

pub(crate) struct Books {
    devices: HashMap<String, DeviceBook>,
    linked: HashMap<String, u64>,
    names: HashMap<String, String>,
    asks: HashMap<String, PictureAsks>,
    stamps: Stamps,
}

impl Books {
    pub(crate) fn new(devices: HashMap<String, DeviceBook>, first_stamp: u64) -> Self {
        Self {
            devices,
            linked: HashMap::new(),
            names: HashMap::new(),
            asks: HashMap::new(),
            stamps: Stamps {
                calls: first_stamp,
                people: first_stamp,
                pictures: first_stamp,
            },
        }
    }

    pub(crate) fn device(&self, device: &str) -> Option<&DeviceBook> {
        self.devices.get(device)
    }

    pub(crate) fn is_linked(&self, device: &str) -> bool {
        self.linked.contains_key(device)
    }

    fn entry(&mut self, device: &str) -> &mut DeviceBook {
        let book = self.devices.entry(device.to_owned()).or_default();
        if let Some(name) = self.names.get(device) {
            book.name.clone_from(name);
        }
        if let Some(&linked_at) = self.linked.get(device) {
            book.linked_at_ms = book.linked_at_ms.max(linked_at);
        }
        book
    }

    fn bump(&mut self, moved: Moved) {
        if moved.people {
            self.stamps.people += 1;
        }
        if moved.calls {
            self.stamps.calls += 1;
        }
    }

    pub(crate) fn people_told(&mut self, device: &str, page: PeoplePage) -> Moved {
        let moved = self.entry(device).people_told(page);
        self.bump(moved);
        moved
    }

    pub(crate) fn calls_told(&mut self, device: &str, page: CallsPage) -> Moved {
        let moved = self.entry(device).calls_told(page);
        self.bump(moved);
        moved
    }

    pub(crate) fn linking(&mut self, seen: &[Seen], now_ms: u64) -> Linking {
        let mut linking = Linking::default();
        let paired: HashSet<&str> = seen.iter().map(|device| device.key.as_str()).collect();
        linking.unpaired = self
            .devices
            .keys()
            .filter(|key| !paired.contains(key.as_str()))
            .cloned()
            .collect();
        for key in &linking.unpaired {
            linking.moved |= self.forget(key);
        }
        let linked_now: HashSet<&str> = seen
            .iter()
            .filter(|device| device.linked)
            .map(|device| device.key.as_str())
            .collect();
        let dropped: Vec<String> = self
            .linked
            .keys()
            .filter(|key| !linked_now.contains(key.as_str()))
            .cloned()
            .collect();
        for key in dropped {
            self.linked.remove(&key);
            self.asks.remove(&key);
            linking.moved |= self.devices.contains_key(&key);
        }
        for device in seen {
            self.names.insert(device.key.clone(), device.name.clone());
            if let Some(book) = self.devices.get_mut(&device.key)
                && book.name != device.name
            {
                book.name.clone_from(&device.name);
                linking.moved = true;
            }
            if device.linked && self.linked_now(&device.key, now_ms) {
                linking.moved = true;
                linking.turned.push(device.key.clone());
            }
        }
        linking
    }

    pub(crate) fn linked_now(&mut self, device: &str, now_ms: u64) -> bool {
        if self.linked.contains_key(device) {
            return false;
        }
        self.linked.insert(device.to_owned(), now_ms);
        let Some(book) = self.devices.get_mut(device) else {
            return false;
        };
        book.link_started(now_ms);
        true
    }

    pub(crate) fn shown(&self) -> Option<&str> {
        self.devices
            .iter()
            .max_by_key(|&(key, book)| (self.is_linked(key), book.linked_at_ms, key))
            .map(|(key, _)| key.as_str())
    }

    pub(crate) fn forget(&mut self, device: &str) -> bool {
        self.linked.remove(device);
        self.names.remove(device);
        self.asks.remove(device);
        let had = self.devices.remove(device).is_some();
        if had {
            self.stamps.people += 1;
            self.stamps.calls += 1;
            self.stamps.pictures += 1;
        }
        had
    }

    pub(crate) fn state(&self, device: &str) -> Option<BookState> {
        let book = self.devices.get(device)?;
        Some(reads::book_state(book, self.is_linked(device), self.stamps))
    }

    pub(crate) fn recent_calls(&self, device: &str, limit: usize) -> Vec<RecentCall> {
        self.devices
            .get(device)
            .map(|book| reads::recent_calls(book, limit))
            .unwrap_or_default()
    }

    pub(crate) fn people(&self, device: &str) -> Vec<Person> {
        self.devices
            .get(device)
            .map(reads::people)
            .unwrap_or_default()
    }

    pub(crate) fn name_for(&self, device: &str, number: &str) -> Option<String> {
        reads::name_for(self.devices.get(device)?, number)
    }

    pub(crate) fn caller(&self, device: &str, number: &str, name: &str) -> Option<Person> {
        reads::caller(self.devices.get(device)?, number, name).cloned()
    }

    pub(crate) fn seen(&mut self, device: &str, now_ms: u64) -> Option<bool> {
        Some(self.devices.get_mut(device)?.seen(now_ms))
    }

    pub(crate) fn picture_hash(&self, device: &str, id: &str) -> Option<String> {
        self.devices.get(device)?.people.get(id)?.picture.clone()
    }

    pub(crate) fn ask_picture(
        &mut self,
        device: &str,
        wanted: Wanted,
        now: Instant,
    ) -> Option<Wanted> {
        let current = self.picture_hash(device, &wanted.id);
        if !self.is_linked(device) || current.as_ref() != Some(&wanted.hash) {
            return None;
        }
        self.asks
            .entry(device.to_owned())
            .or_default()
            .want(wanted, now)
    }

    pub(crate) fn picture_answered(&mut self, device: &str, hash: &str, now: Instant) -> Answered {
        let wanted = self.picture_wanted(device, hash);
        match self.asks.get_mut(device) {
            Some(asks) => {
                let mut answered = asks.answered(hash, now);
                answered.taken &= wanted;
                answered
            }
            None => Answered {
                taken: false,
                next: None,
            },
        }
    }

    pub(crate) fn picture_overdue(&mut self, device: &str, now: Instant) -> Option<Wanted> {
        self.asks.get_mut(device)?.overdue(now)
    }

    pub(crate) fn picture_wanted(&self, device: &str, hash: &str) -> bool {
        self.devices.get(device).is_some_and(|book| {
            book.people
                .values()
                .any(|person| person.picture.as_deref() == Some(hash))
        })
    }

    pub(crate) fn picture_written(&mut self) {
        self.stamps.pictures += 1;
    }
}
