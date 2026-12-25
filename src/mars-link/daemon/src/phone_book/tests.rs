use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mars_link_core::lock;
use serde_json::Value;
use serde_json::json;

use super::book::CallKind;
use super::book::DeviceBook;
use super::book::MOST_CALLS;
use super::book::Need;
use super::books::Books;
use super::books::Seen;
use super::numbers::NumberIndex;
use super::pages::CallsPage;
use super::pages::PeoplePage;
use super::pictures::PictureAsks;
use super::pictures::Wanted;
use super::pictures::checked_jpeg;
use super::saver::Disk;
use super::saver::Save;
use super::saver::write_batch;
use crate::hash::hash_of;

const PHONE: &str = "phoneKey_1";
const TABLET: &str = "tabletKey_2";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0 a tiny picture";

fn people(body: Value) -> PeoplePage {
    PeoplePage::read(body).expect("a contacts page")
}

fn calls(body: Value) -> CallsPage {
    CallsPage::read(body).expect("a call history page")
}

fn alice() -> Value {
    json!({"id": 1, "name": "Alice", "numbers": [{"number": "+1 555 010 0001", "label": "Mobile"}]})
}

fn bob() -> Value {
    json!({"id": "2", "name": "Bob", "numbers": [{"number": "555-010-0002", "label": "Work"}],
           "starred": true, "picture": hash_of(JPEG)})
}

fn charlie() -> Value {
    json!({"id": 3, "name": "Charlie", "numbers": [{"number": "5550100003", "label": ""}]})
}

fn call(id: u64, number: &str, kind: &str, when: u64) -> Value {
    json!({"id": id, "number": number, "kind": kind, "when": when, "seconds": 30})
}

fn names(book: &DeviceBook) -> Vec<&str> {
    book.people
        .values()
        .map(|person| person.name.as_str())
        .collect()
}

fn linked(key: &str) -> Seen {
    Seen {
        key: key.to_owned(),
        name: format!("{key} name"),
        linked: true,
    }
}

#[test]
fn a_full_sync_shows_the_old_book_until_its_last_page() {
    let mut book = DeviceBook::default();
    book.people_told(people(
        json!({"full": true, "upto": 10, "people": [charlie()], "more": false}),
    ));
    let first = book.people_told(people(
        json!({"full": true, "upto": 20, "people": [alice()], "more": true}),
    ));
    assert!(!first.people);
    assert_eq!(names(&book), ["Charlie"]);
    assert_eq!(book.people_upto_ms, 10);
    let last = book.people_told(people(
        json!({"upto": 30, "people": [bob()], "more": false}),
    ));
    assert!(last.people);
    assert_eq!(names(&book), ["Alice", "Bob"]);
    assert_eq!(book.people_upto_ms, 30);
}

#[test]
fn a_full_sync_that_never_ends_is_dropped_when_the_link_starts_again() {
    let mut book = DeviceBook::default();
    book.people_told(people(json!({"full": true, "people": [charlie()]})));
    book.people_told(people(
        json!({"full": true, "people": [alice()], "more": true}),
    ));
    book.link_started(50);
    book.people_told(people(json!({"people": [bob()]})));
    assert_eq!(names(&book), ["Bob", "Charlie"]);
    assert_eq!(book.linked_at_ms, 50);
}

#[test]
fn a_full_call_history_is_swapped_in_once_it_ends() {
    let mut book = DeviceBook::default();
    book.calls_told(calls(
        json!({"full": true, "calls": [call(1, "5550100001", "in", 10)]}),
    ));
    let first = book.calls_told(calls(
        json!({"full": true, "calls": [call(2, "5550100002", "out", 20)], "more": true}),
    ));
    assert!(!first.calls);
    assert_eq!(book.calls.len(), 1);
    assert_eq!(book.calls[0].id, "1");
    let last = book.calls_told(calls(
        json!({"calls": [call(3, "5550100003", "in", 30)], "more": false}),
    ));
    assert!(last.calls);
    let ids: Vec<&str> = book.calls.iter().map(|call| call.id.as_str()).collect();
    assert_eq!(ids, ["3", "2"]);
    assert_eq!(book.newest_call_ms(), 30);
}

#[test]
fn an_incremental_page_replaces_and_removes_by_id() {
    let mut book = DeviceBook::default();
    book.people_told(people(
        json!({"full": true, "upto": 5, "people": [alice(), bob()]}),
    ));
    let renamed = json!({"id": 1, "name": "Alice Two", "numbers": [{"number": "5550100001"}]});
    let moved = book.people_told(people(
        json!({"upto": 6, "people": [renamed, charlie()], "gone": ["2"]}),
    ));
    assert!(moved.people);
    assert_eq!(names(&book), ["Alice Two", "Charlie"]);
    let again = book.people_told(people(json!({"upto": 7, "people": [charlie()]})));
    assert!(!again.people);
}

#[test]
fn people_without_numbers_are_not_kept() {
    let mut book = DeviceBook::default();
    let nobody = json!({"id": 9, "name": "Alice", "numbers": [{"number": "  "}]});
    book.people_told(people(json!({"full": true, "people": [nobody]})));
    assert!(book.people.is_empty());
}

#[test]
fn a_refusal_is_kept_as_a_need_until_a_page_arrives() {
    let mut book = DeviceBook::default();
    assert!(book.people_told(people(json!({"needs": "contacts"}))).phone);
    assert!(book.calls_told(calls(json!({"needs": "call_log"}))).phone);
    assert_eq!(
        book.needs.iter().copied().collect::<Vec<_>>(),
        [Need::Contacts, Need::CallLog]
    );
    book.people_told(people(json!({"full": true, "people": [alice()]})));
    assert_eq!(
        book.needs.iter().copied().collect::<Vec<_>>(),
        [Need::CallLog]
    );
}

#[test]
fn call_history_merges_newest_first_and_keeps_at_most_the_newest() {
    let mut book = DeviceBook::default();
    let many: Vec<Value> = (0..u64::try_from(MOST_CALLS).unwrap() + 5)
        .map(|id| call(id, "5550100001", "in", 1000 + id))
        .collect();
    book.calls_told(calls(json!({"full": true, "calls": many})));
    assert_eq!(book.calls.len(), MOST_CALLS);
    assert_eq!(
        book.calls[0].when_ms,
        1000 + u64::try_from(MOST_CALLS).unwrap() + 4
    );
    book.calls_told(calls(
        json!({"calls": [call(4, "5550100001", "missed", 99_999)]}),
    ));
    assert_eq!(book.calls.len(), MOST_CALLS);
    assert_eq!(book.calls[0].id, "4");
    assert_eq!(book.calls[0].kind, CallKind::Missed);
    assert_eq!(book.newest_call_ms(), 99_999);
}

#[test]
fn unknown_call_kinds_are_left_out() {
    let mut book = DeviceBook::default();
    book.calls_told(calls(
        json!({"full": true, "calls": [call(1, "5550100001", "odd", 5)]}),
    ));
    assert!(book.calls.is_empty());
}

#[test]
fn missed_counts_only_calls_after_seen() {
    let mut book = DeviceBook::default();
    book.calls_told(calls(
        json!({"full": true, "calls": [call(1, "5550100001", "missed", 100)]}),
    ));
    assert_eq!(book.missed(), 0);
    book.calls_told(calls(json!({"calls": [
        call(2, "5550100002", "missed", 200),
        call(3, "5550100003", "in", 300),
        call(4, "5550100003", "missed", 400),
    ]})));
    assert_eq!(book.missed(), 2);
    assert!(book.seen(350));
    assert_eq!(book.missed(), 0);
    book.calls_told(calls(
        json!({"calls": [call(5, "5550100001", "missed", 500)]}),
    ));
    assert_eq!(book.missed(), 1);
}

#[test]
fn a_phone_with_no_calls_yet_counts_its_first_missed_call() {
    let mut book = DeviceBook::default();
    book.calls_told(calls(json!({"full": true, "calls": []})));
    book.calls_told(calls(
        json!({"calls": [call(1, "5550100001", "missed", 100)]}),
    ));
    assert_eq!(book.missed(), 1);
}

#[test]
fn numbers_match_by_their_ending_with_at_least_seven_digits() {
    let mut book = DeviceBook::default();
    book.people_told(people(json!({"full": true, "people": [alice()]})));
    let index = NumberIndex::new(book.people.values());
    let found = |number: &str| index.find(number).map(|person| person.name.as_str());
    assert_eq!(found("5550100001"), Some("Alice"));
    assert_eq!(found("0 555 010 0001"), Some("Alice"));
    assert_eq!(found("+1 (555) 010-0001"), Some("Alice"));
    assert_eq!(found("0100001"), Some("Alice"));
    assert_eq!(found("100001"), None);
    assert_eq!(found("5550100002"), None);
    assert_eq!(found("5550100001,,123"), Some("Alice"));
    assert_eq!(found(""), None);
}

#[test]
fn recent_calls_take_the_name_from_the_book() {
    let mut books = Books::new(HashMap::new(), 1);
    books.people_told(
        PHONE,
        people(json!({"full": true, "people": [alice(), bob()]})),
    );
    books.calls_told(PHONE, calls(json!({"full": true, "calls": [
        json!({"id": 1, "number": "5550100001", "name": "Old name", "kind": "out", "when": 20,
               "seconds": 61, "sim": "a"}),
        json!({"id": 2, "number": "5550109999", "name": "Charlie", "kind": "in", "when": 10, "seconds": 0}),
    ]})));
    assert!(books.recent_calls(TABLET, 10).is_empty());
    let rows = books.recent_calls(PHONE, 10);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name.as_deref(), Some("Alice"));
    assert_eq!(rows[0].person.as_deref(), Some("1"));
    assert_eq!(rows[0].length, Duration::from_secs(61));
    assert_eq!(rows[0].sim.as_deref(), Some("a"));
    assert_eq!(rows[1].name.as_deref(), Some("Charlie"));
    assert_eq!(rows[1].person, None);
    assert_eq!(books.recent_calls(PHONE, 1).len(), 1);
}

#[test]
fn the_state_follows_linking_and_names() {
    let mut books = Books::new(HashMap::new(), 1);
    assert_eq!(books.state(PHONE), None);
    books.linking(&[linked(PHONE)], 100);
    books.people_told(PHONE, people(json!({"full": true, "people": [alice()]})));
    let state = books.state(PHONE).expect("a book");
    assert!(state.linked);
    assert_eq!(state.name, "phoneKey_1 name");
    assert_eq!(books.device(PHONE).map(|book| book.linked_at_ms), Some(100));
    let unlinked = Seen {
        linked: false,
        ..linked(PHONE)
    };
    let linking = books.linking(&[unlinked], 200);
    assert!(linking.moved);
    assert!(linking.turned.is_empty());
    assert!(!books.state(PHONE).expect("a book").linked);
    let relinked = books.linking(&[linked(PHONE)], 300);
    assert_eq!(relinked.turned, [PHONE]);
    assert_eq!(books.device(PHONE).map(|book| book.linked_at_ms), Some(300));
}

#[test]
fn a_book_whose_device_is_no_longer_paired_is_dropped() {
    let mut books = Books::new(HashMap::new(), 1);
    books.people_told(PHONE, people(json!({"full": true, "people": [alice()]})));
    books.people_told(TABLET, people(json!({"full": true, "people": [bob()]})));
    let linking = books.linking(&[linked(TABLET)], 100);
    assert_eq!(linking.unpaired, [PHONE]);
    assert!(linking.moved);
    assert_eq!(books.state(PHONE), None);
    assert!(books.state(TABLET).is_some());
}

#[test]
fn the_book_shown_is_the_most_recently_linked_one() {
    let mut books = Books::new(HashMap::new(), 1);
    assert_eq!(books.shown(), None);
    books.people_told(PHONE, people(json!({"full": true, "people": [alice()]})));
    books.people_told(TABLET, people(json!({"full": true, "people": [bob()]})));
    let off = |key: &str| Seen {
        linked: false,
        ..linked(key)
    };
    books.linking(&[linked(PHONE), off(TABLET)], 100);
    books.linking(&[linked(PHONE), linked(TABLET)], 200);
    assert_eq!(books.shown(), Some(TABLET));
    books.linking(&[linked(PHONE), off(TABLET)], 300);
    assert_eq!(books.shown(), Some(PHONE));
    books.linking(&[off(PHONE), off(TABLET)], 400);
    assert_eq!(books.shown(), Some(TABLET));
}

#[test]
fn stamps_move_when_their_part_changes() {
    let mut books = Books::new(HashMap::new(), 1);
    books.calls_told(PHONE, calls(json!({"full": true, "calls": []})));
    let before = books.state(PHONE).expect("a book").stamps;
    books.people_told(PHONE, people(json!({"full": true, "people": [alice()]})));
    books.people_told(PHONE, people(json!({"people": [alice()]})));
    books.picture_written();
    let after = books.state(PHONE).expect("a book").stamps;
    assert_eq!(after.people, before.people + 1);
    assert_eq!(after.calls, before.calls);
    assert_eq!(after.pictures, before.pictures + 1);
}

#[test]
fn calls_seen_clears_missed_on_the_phone() {
    let mut books = Books::new(HashMap::new(), 1);
    books.calls_told(PHONE, calls(json!({"full": true, "calls": []})));
    books.calls_told(
        PHONE,
        calls(json!({"calls": [call(1, "5550100001", "missed", 100)]})),
    );
    assert_eq!(books.state(PHONE).expect("a book").missed, 1);
    assert_eq!(books.seen(PHONE, 150), Some(true));
    assert_eq!(books.state(PHONE).expect("a book").missed, 0);
    assert_eq!(books.seen(TABLET, 150), None);
}

fn wanted(id: &str, hash: &str) -> Wanted {
    Wanted {
        id: id.to_owned(),
        hash: hash.to_owned(),
    }
}

#[test]
fn a_picture_is_asked_for_one_at_a_time() {
    let now = Instant::now();
    let mut asks = PictureAsks::default();
    let first = wanted("1", "00000000000000aa");
    let second = wanted("2", "00000000000000bb");
    assert_eq!(asks.want(first.clone(), now), Some(first.clone()));
    assert_eq!(asks.want(second.clone(), now), None);
    assert_eq!(asks.want(first.clone(), now), None);
    let answered = asks.answered(&first.hash, now);
    assert!(answered.taken);
    assert_eq!(answered.next, Some(second.clone()));
    assert_eq!(asks.answered(&second.hash, now).next, None);
    assert_eq!(asks.want(first, now), None);
}

#[test]
fn a_picture_not_asked_for_is_not_taken() {
    let now = Instant::now();
    let mut asks = PictureAsks::default();
    asks.want(wanted("1", "00000000000000aa"), now);
    let answered = asks.answered("00000000000000cc", now);
    assert!(!answered.taken);
    assert_eq!(answered.next, None);
}

#[test]
fn an_unanswered_ask_is_put_back_once_after_the_limit() {
    let now = Instant::now();
    let mut asks = PictureAsks::default();
    let first = wanted("1", "00000000000000aa");
    let second = wanted("2", "00000000000000bb");
    asks.want(first.clone(), now);
    asks.want(second.clone(), now);
    assert_eq!(asks.overdue(now + Duration::from_secs(5)), None);
    let later = now + Duration::from_secs(16);
    assert_eq!(asks.overdue(later), Some(second.clone()));
    let latest = later + Duration::from_secs(16);
    assert_eq!(asks.overdue(latest), Some(first.clone()));
    let last = latest + Duration::from_secs(16);
    assert_eq!(asks.overdue(last), Some(second));
    let after = last + Duration::from_secs(16);
    assert_eq!(asks.overdue(after), None);
    assert_eq!(asks.want(first, after), None);
}

#[test]
fn a_picture_must_match_its_hash_and_be_a_jpeg() {
    let hash = hash_of(JPEG);
    assert_eq!(
        checked_jpeg(&STANDARD.encode(JPEG), &hash).as_deref(),
        Some(JPEG)
    );
    assert_eq!(
        checked_jpeg(&STANDARD.encode(JPEG), "00000000000000aa"),
        None
    );
    let png = b"\x89PNG not a jpeg";
    assert_eq!(checked_jpeg(&STANDARD.encode(png), &hash_of(png)), None);
    let huge = "A".repeat(100 * 1024);
    assert_eq!(checked_jpeg(&huge, &hash), None);
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mars-link-phone-book-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn stored(scratch: &Scratch) -> (Disk, Mutex<Books>) {
    let disk = Disk::new(scratch.path());
    let mut books = Books::new(HashMap::new(), 1);
    books.linking(&[linked(PHONE)], 100);
    books.people_told(
        PHONE,
        people(json!({"full": true, "people": [alice(), bob()]})),
    );
    (disk, Mutex::new(books))
}

#[test]
fn a_saved_book_and_picture_load_back() {
    let scratch = Scratch::new("load");
    let (disk, books) = stored(&scratch);
    let hash = hash_of(JPEG);
    let written = write_batch(
        &disk,
        &books,
        vec![
            Save::Book(PHONE.to_owned()),
            Save::Picture {
                device: PHONE.to_owned(),
                hash: hash.clone(),
                jpeg: JPEG.to_vec(),
            },
            Save::Picture {
                device: PHONE.to_owned(),
                hash: "00000000000000aa".to_owned(),
                jpeg: JPEG.to_vec(),
            },
        ],
    );
    assert_eq!(written, 1);
    let loaded = disk.load();
    assert_eq!(names(&loaded[PHONE]), ["Alice", "Bob"]);
    assert!(disk.pictures.path(PHONE, &hash).is_file());
    assert_eq!(lock(&books).picture_hash(PHONE, "2"), Some(hash));
}

#[test]
fn a_caller_is_found_by_number_or_by_a_name_only_one_person_has() {
    let mut books = Books::new(HashMap::new(), 1);
    let other_bob = json!({"id": 9, "name": "Bob", "numbers": [{"number": "555-010-0009"}]});
    books.people_told(
        PHONE,
        people(json!({"full": true, "people": [alice(), bob()]})),
    );
    let id = |books: &Books, number: &str, name: &str| {
        books.caller(PHONE, number, name).map(|person| person.id)
    };
    assert_eq!(id(&books, "5550100002", "Call").as_deref(), Some("2"));
    assert_eq!(id(&books, "", "Bob").as_deref(), Some("2"));
    assert_eq!(id(&books, "5550109999", "Bob"), None);
    assert_eq!(id(&books, "", "Charlie"), None);
    books.people_told(PHONE, people(json!({"people": [other_bob]})));
    assert_eq!(id(&books, "", "Bob"), None);
    assert_eq!(id(&books, "5550100009", "Bob").as_deref(), Some("9"));
}

#[test]
fn a_missing_picture_is_asked_for_while_linked() {
    let scratch = Scratch::new("ask");
    let (_disk, books) = stored(&scratch);
    let hash = hash_of(JPEG);
    let now = Instant::now();
    let ask = lock(&books).ask_picture(PHONE, wanted("2", &hash), now);
    assert_eq!(ask.map(|ask| ask.id).as_deref(), Some("2"));
    assert_eq!(lock(&books).picture_hash(PHONE, "1"), None);
    let stale = lock(&books).ask_picture(PHONE, wanted("1", &hash), now);
    assert_eq!(stale, None);
    assert!(lock(&books).picture_answered(PHONE, &hash, now).taken);
    let unlinked = Seen {
        linked: false,
        ..linked(PHONE)
    };
    lock(&books).linking(&[unlinked], 200);
    assert_eq!(
        lock(&books).ask_picture(PHONE, wanted("2", &hash), now),
        None
    );
}

#[test]
fn forget_deletes_the_book_and_its_pictures() {
    let scratch = Scratch::new("forget");
    let (disk, books) = stored(&scratch);
    let hash = hash_of(JPEG);
    write_batch(
        &disk,
        &books,
        vec![
            Save::Book(PHONE.to_owned()),
            Save::Picture {
                device: PHONE.to_owned(),
                hash: hash.clone(),
                jpeg: JPEG.to_vec(),
            },
        ],
    );
    assert!(lock(&books).forget(PHONE));
    write_batch(
        &disk,
        &books,
        vec![Save::Book(PHONE.to_owned()), Save::Forget(PHONE.to_owned())],
    );
    assert!(disk.load().is_empty());
    assert!(!disk.pictures.path(PHONE, &hash).exists());
    assert!(!scratch.path().join("phone-pictures").join(PHONE).exists());
    assert_eq!(lock(&books).state(PHONE), None);
}

#[test]
fn a_sweep_drops_pictures_no_one_uses() {
    let scratch = Scratch::new("sweep");
    let (disk, books) = stored(&scratch);
    let hash = hash_of(JPEG);
    write_batch(
        &disk,
        &books,
        vec![Save::Picture {
            device: PHONE.to_owned(),
            hash: hash.clone(),
            jpeg: JPEG.to_vec(),
        }],
    );
    lock(&books).people_told(PHONE, people(json!({"gone": [2]})));
    write_batch(&disk, &books, vec![Save::Sweep(PHONE.to_owned())]);
    assert!(!disk.pictures.path(PHONE, &hash).exists());
}

#[test]
fn a_prune_drops_books_and_pictures_of_devices_no_longer_paired() {
    let scratch = Scratch::new("prune");
    let (disk, books) = stored(&scratch);
    lock(&books).people_told(TABLET, people(json!({"full": true, "people": [bob()]})));
    let hash = hash_of(JPEG);
    let picture = |device: &str| Save::Picture {
        device: device.to_owned(),
        hash: hash.clone(),
        jpeg: JPEG.to_vec(),
    };
    write_batch(
        &disk,
        &books,
        vec![
            Save::Book(PHONE.to_owned()),
            Save::Book(TABLET.to_owned()),
            picture(PHONE),
            picture(TABLET),
        ],
    );
    let paired: HashSet<String> = HashSet::from([TABLET.to_owned()]);
    write_batch(&disk, &books, vec![Save::Prune(paired)]);
    let loaded = disk.load();
    assert!(!loaded.contains_key(PHONE));
    assert!(loaded.contains_key(TABLET));
    assert!(!disk.pictures.path(PHONE, &hash).exists());
    assert!(disk.pictures.path(TABLET, &hash).is_file());
}
