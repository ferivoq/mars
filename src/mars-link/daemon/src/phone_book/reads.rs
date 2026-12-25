use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use super::book::CallKind;
use super::book::DeviceBook;
use super::book::Need;
use super::book::Person;
use super::numbers::NumberIndex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stamps {
    pub(crate) calls: u64,
    pub(crate) people: u64,
    pub(crate) pictures: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecentCall {
    pub(crate) id: String,
    pub(crate) number: String,
    pub(crate) name: Option<String>,
    pub(crate) person: Option<String>,
    pub(crate) picture: Option<String>,
    pub(crate) kind: CallKind,
    pub(crate) when: SystemTime,
    pub(crate) length: Duration,
    pub(crate) sim: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BookState {
    pub(crate) name: String,
    pub(crate) linked: bool,
    pub(crate) missed: u32,
    pub(crate) needs: Vec<Need>,
    pub(crate) stamps: Stamps,
}

pub(crate) fn recent_calls(book: &DeviceBook, limit: usize) -> Vec<RecentCall> {
    let index = NumberIndex::new(book.people.values());
    book.calls
        .iter()
        .take(limit)
        .map(|call| {
            let person = index.find(&call.number);
            RecentCall {
                id: call.id.clone(),
                number: call.number.clone(),
                name: person
                    .map(|person| person.name.clone())
                    .filter(|name| !name.is_empty())
                    .or_else(|| call.name.clone()),
                person: person.map(|person| person.id.clone()),
                picture: person.and_then(|person| person.picture.clone()),
                kind: call.kind,
                when: UNIX_EPOCH + Duration::from_millis(call.when_ms),
                length: Duration::from_secs(call.seconds),
                sim: call.sim.clone(),
            }
        })
        .collect()
}

pub(crate) fn people(book: &DeviceBook) -> Vec<Person> {
    let mut people: Vec<Person> = book.people.values().cloned().collect();
    people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.id.clone()));
    people
}

pub(crate) fn name_for(book: &DeviceBook, number: &str) -> Option<String> {
    NumberIndex::new(book.people.values())
        .find(number)
        .map(|person| person.name.clone())
        .filter(|name| !name.is_empty())
}

pub(crate) fn caller<'book>(
    book: &'book DeviceBook,
    number: &str,
    name: &str,
) -> Option<&'book Person> {
    if !number.is_empty() {
        return NumberIndex::new(book.people.values()).find(number);
    }
    let mut named = book.people.values().filter(|person| person.name == name);
    named.next().filter(|_| named.next().is_none())
}

pub(crate) fn book_state(book: &DeviceBook, linked: bool, stamps: Stamps) -> BookState {
    BookState {
        name: book.name.clone(),
        linked,
        missed: book.missed(),
        needs: book.needs.iter().copied().collect(),
        stamps,
    }
}
