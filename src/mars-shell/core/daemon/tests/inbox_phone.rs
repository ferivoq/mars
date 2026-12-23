#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]
#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the arguments a fake ignores"
)]

pub mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use common::demo::Follow;
use common::{Bus, BusKind, Core, LONG_WAIT, eventually, snap};
use mars_core_proto::client::Client;
use mars_core_proto::{Role, topic};
use serde_json::json;
use zbus::zvariant::{OwnedValue, Value as BusValue};

type Log = Arc<Mutex<Vec<String>>>;
type Dict = HashMap<String, OwnedValue>;

struct Phone {
    log: Log,
    chats: bool,
    call: Dict,
    linked: Dict,
    people: Vec<Dict>,
    calls: Vec<Dict>,
}

fn said(value: impl Into<BusValue<'static>>) -> OwnedValue {
    OwnedValue::try_from(value.into()).unwrap()
}

fn dict(pairs: Vec<(&str, OwnedValue)>) -> Dict {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn copy(d: &Dict) -> Dict {
    d.iter()
        .map(|(k, v)| (k.clone(), v.try_clone().unwrap()))
        .collect()
}

fn calls_only(log: &Log) -> Phone {
    Phone {
        log: Arc::clone(log),
        chats: false,
        call: HashMap::new(),
        linked: HashMap::new(),
        people: Vec::new(),
        calls: Vec::new(),
    }
}

fn linked_phone() -> Dict {
    let sim = dict(vec![("id", said("s1")), ("label", said("SIM 1"))]);
    dict(vec![
        ("device", said("d1")),
        ("name", said("Pixel")),
        ("linked", said(true)),
        ("sims", said(vec![sim])),
        ("default_sim", said("s1")),
        ("missed", said(2_u32)),
        ("needs", said(vec!["phone_calls".to_owned()])),
        ("calls", said(1_u64)),
        ("people", said(1_u64)),
        ("pictures", said(1_u64)),
    ])
}

fn person(id: &str, name: &str, number: &str) -> Dict {
    let number = dict(vec![
        ("number", said(number.to_owned())),
        ("label", said("mobile")),
    ]);
    dict(vec![
        ("id", said(id.to_owned())),
        ("name", said(name.to_owned())),
        ("numbers", said(vec![number])),
        ("starred", said(false)),
    ])
}

fn pictured(mut person: Dict, hash: &str, path: &str) -> Dict {
    person.insert("picture".into(), said(hash.to_owned()));
    if !path.is_empty() {
        person.insert("picture_path".into(), said(path.to_owned()));
    }
    person
}

fn logged_call(id: &str, number: &str, kind: &str, person: (&str, &str)) -> Dict {
    let mut call = dict(vec![
        ("id", said(id.to_owned())),
        ("number", said(number.to_owned())),
        ("kind", said(kind.to_owned())),
        ("when", said(1_700_000_000_000_i64)),
        ("seconds", said(0_u32)),
    ]);
    let (id, name) = person;
    if !id.is_empty() {
        call.insert("person".into(), said(id.to_owned()));
        call.insert("name".into(), said(name.to_owned()));
    }
    call
}

fn ringing() -> Dict {
    HashMap::from([
        ("id".to_string(), said("k1")),
        ("state".to_string(), said("ringing")),
        ("name".to_string(), said("A Person")),
        ("line".to_string(), said("+1 555 0100")),
        ("phone".to_string(), said(true)),
        ("answer".to_string(), said(true)),
        ("decline".to_string(), said(true)),
    ])
}

impl Phone {
    fn log(&self, method: &str) {
        self.log.lock().unwrap().push(method.into());
    }
}

#[zbus::interface(name = "org.mars.Inbox1")]
#[expect(clippy::unused_self, reason = "zbus serves a fake through &self")]
impl Phone {
    fn answer(&self) {
        self.log("Answer");
    }
    fn hang_up(&self) {
        self.log("HangUp");
    }
    fn list_chats(&self, _limit: u32, _search: &str) -> Vec<(String, String)> {
        self.log("ListChats");
        Vec::new()
    }
    fn get_chat(&self, _chat: &str) -> Dict {
        self.log("GetChat");
        HashMap::new()
    }
    fn recent_calls(&self, limit: u32) -> Vec<Dict> {
        self.calls.iter().take(limit as usize).map(copy).collect()
    }
    fn phone_book(&self) -> Vec<Dict> {
        self.people.iter().map(copy).collect()
    }
    fn contact_picture(&self, id: &str) -> String {
        self.log(&format!("ContactPicture {id}"));
        String::new()
    }
    fn name_for(&self, number: &str) -> String {
        self.log(&format!("NameFor {number}"));
        match number {
            "+15550100" => "Alice Martin".into(),
            _ => String::new(),
        }
    }
    fn dial(&self, number: &str, sim: &str) {
        self.log(&format!("Dial {number} {sim}"));
    }
    fn send_tones(&self, tones: &str) {
        self.log(&format!("SendTones {tones}"));
    }
    fn sound_to_phone(&self) {
        self.log("SoundToPhone");
    }
    fn sound_here(&self) {
        self.log("SoundHere");
    }
    fn close(&self) {
        self.log("Close");
    }
    fn calls_seen(&self) {
        self.log("CallsSeen");
    }
    #[zbus(property)]
    fn state(&self) -> String {
        "connected".into()
    }
    #[zbus(property)]
    fn unread(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn account(&self) -> String {
        "Pixel".into()
    }
    #[zbus(property)]
    fn chats(&self) -> bool {
        self.chats
    }
    #[zbus(property)]
    fn call(&self) -> Dict {
        copy(&self.call)
    }
    #[zbus(property)]
    fn phone(&self) -> Dict {
        copy(&self.linked)
    }
}

async fn serve(address: &str, phone: Phone) -> zbus::Connection {
    zbus::connection::Builder::address(address)
        .unwrap()
        .name("org.mars.Inbox.Phone")
        .unwrap()
        .serve_at("/org/mars/Inbox", phone)
        .unwrap()
        .build()
        .await
        .unwrap()
}

#[test]
fn a_service_without_chats_only_brings_its_call() {
    let bus = Bus::start(BusKind::Session);
    let rt = runtime();
    let log: Log = Arc::default();
    let _phone = rt.block_on(serve(
        &bus.address,
        Phone {
            call: ringing(),
            ..calls_only(&log)
        },
    ));
    let core = Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", bus.address.as_str())],
    );

    eventually(LONG_WAIT, || {
        snap(&core.socket(), "inbox.call")["service"] == "Phone"
    });
    let call = snap(&core.socket(), "inbox.call");
    assert_eq!(
        (&call["service_name"], &call["line"], &call["phone"]),
        (&json!("Pixel"), &json!("+1 555 0100"), &json!(true))
    );
    assert_eq!(snap(&core.socket(), "inbox.services"), json!([]));
    assert_eq!(snap(&core.socket(), "inbox.bar")["on"], false);
    assert_eq!(snap(&core.socket(), "inbox.bar")["state"], "quiet");
    assert_eq!(snap(&core.socket(), "inbox.recent"), json!([]));

    let mut ui = core.client(Role::Ui);
    for verb in ["inbox.call_answer", "inbox.call_hang_up"] {
        ui.call(verb, json!({"service": "Phone"})).unwrap().unwrap();
    }
    eventually(LONG_WAIT, || log.lock().unwrap().len() >= 2);
    assert_eq!(*log.lock().unwrap(), ["Answer", "HangUp"]);
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

fn phone_with_people_and_calls(log: &Log) -> Phone {
    Phone {
        linked: linked_phone(),
        people: vec![
            pictured(person("3", "Charlie Park", "+1 555 0119"), "cc", ""),
            person("1", "Alice Martin", "+1 555 0100"),
            pictured(person("2", "Bob Chen", "555-0187"), "bb", "/pictures/2.jpg"),
            person("4", "Charlie Letters", "1-800-FLOWERS"),
        ],
        calls: vec![
            logged_call("c1", "+15550100", "missed", ("1", "Alice Martin")),
            logged_call("c2", "+1 555 0100", "missed", ("1", "Alice Martin")),
            logged_call("c3", "+15550199", "in", ("", "")),
        ],
        ..calls_only(log)
    }
}

fn rows_of(core: &Core, topic: &str) -> Vec<serde_json::Value> {
    snap(&core.socket(), topic)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn people_show(core: &Core, log: &Log) {
    eventually(LONG_WAIT, || {
        snap(&core.socket(), "inbox.phone")["on"] == true
    });
    let phone = snap(&core.socket(), "inbox.phone");
    assert_eq!(
        (
            &phone["device_name"],
            &phone["missed"],
            &phone["sims"][0]["label"]
        ),
        (&json!("Pixel"), &json!(2), &json!("SIM 1"))
    );
    assert_eq!(
        (&phone["default_sim"], &phone["needs"]),
        (&json!("s1"), &json!(["phone_calls"]))
    );
    eventually(LONG_WAIT, || rows_of(core, "inbox.phone_people").len() == 3);
    let names: Vec<serde_json::Value> = rows_of(core, "inbox.phone_people")
        .iter()
        .map(|p| p["name"].clone())
        .collect();
    assert_eq!(
        names,
        [
            json!("Alice Martin"),
            json!("Bob Chen"),
            json!("Charlie Park")
        ]
    );
    let people = rows_of(core, "inbox.phone_people");
    assert_eq!(people[1]["picture"], "/pictures/2.jpg");
    assert!(people[2].get("picture").is_none());
    let found = rows_of(core, &topic::join("inbox.phone_people", &["search", "ali"]));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["id"], "1");
    let found = rows_of(
        core,
        &topic::join("inbox.phone_people", &["search", "charlie"]),
    );
    assert_eq!(found.len(), 1);
    eventually(LONG_WAIT, || {
        log.lock()
            .unwrap()
            .iter()
            .any(|line| line == "ContactPicture 3")
    });
}

fn the_calls_line_shows_what_was_missed(core: &Core) {
    let overview = snap(&core.socket(), "inbox.overview");
    let lines = overview["views"].as_array().unwrap();
    assert!(
        lines
            .iter()
            .filter(|line| !line.is_null())
            .all(|line| line["account"] == false)
    );
    let calls_line = lines
        .iter()
        .find(|line| line["view"] == "calls")
        .cloned()
        .unwrap();
    assert_eq!(
        (
            &calls_line["name"],
            &calls_line["unread"],
            &calls_line["account"]
        ),
        (&json!("Calls"), &json!("2"), &json!(false))
    );
}

fn recent_calls_show_while_the_window_does(core: &Core, ui: &mut Client) {
    ui.call("ui.shown", json!({"surfaces": ["messages"]}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || rows_of(core, "inbox.calls").len() == 2);
    let calls = rows_of(core, "inbox.calls");
    assert_eq!(
        (
            &calls[0]["name"],
            &calls[0]["count"],
            &calls[0]["kind"],
            &calls[0]["person"]
        ),
        (
            &json!("Alice Martin"),
            &json!(2),
            &json!("missed"),
            &json!("1")
        )
    );
    assert_eq!(
        (&calls[1]["count"], &calls[1]["kind"]),
        (&json!(1), &json!("in"))
    );
    ui.call("ui.shown", json!({"surfaces": []}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || rows_of(core, "inbox.calls").is_empty());
}

fn acts_reach_the_phone(ui: &mut Client, log: &Log) {
    log.lock().unwrap().clear();
    for (verb, args) in [
        ("inbox.call_number", json!({"number": "tel:+15550100"})),
        (
            "inbox.call_tones",
            json!({"service": "Phone", "tones": "12#"}),
        ),
        ("inbox.call_to_phone", json!({"service": "Phone"})),
        ("inbox.call_here", json!({"service": "Phone"})),
        ("inbox.call_close", json!({"service": "Phone"})),
        ("inbox.calls_seen", json!({})),
    ] {
        ui.call(verb, args).unwrap().unwrap();
    }
    eventually(LONG_WAIT, || log.lock().unwrap().len() >= 6);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "Dial +15550100 ",
            "SendTones 12#",
            "SoundToPhone",
            "SoundHere",
            "Close",
            "CallsSeen"
        ]
    );
    let refused = ui.call("inbox.call_number", json!({"number": "call bob"}));
    assert!(refused.unwrap().is_err());
    let refused = ui.call(
        "inbox.call_start",
        json!({"service": "Phone", "chat": "+15550100"}),
    );
    assert!(refused.unwrap().is_err());
    let refused = ui.call(
        "inbox.call_tones",
        json!({"service": "Phone", "tones": "12x"}),
    );
    assert!(refused.unwrap().is_err());
}

#[test]
fn a_linked_phone_brings_its_people_calls_and_the_calls_view() {
    let bus = Bus::start(BusKind::Session);
    let rt = runtime();
    let log: Log = Arc::default();
    let _phone = rt.block_on(serve(&bus.address, phone_with_people_and_calls(&log)));
    let core = Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", bus.address.as_str())],
    );
    people_show(&core, &log);
    the_calls_line_shows_what_was_missed(&core);
    let mut ui = core.client(Role::Ui);
    let read = ui
        .call("inbox.phone_number", json!({"text": "tel:+1-555-0100"}))
        .unwrap()
        .unwrap();
    assert_eq!(
        read,
        json!({"number": "+15550100", "shown": "+1 555 0100", "name": "Alice Martin"})
    );
    let read = ui
        .call("inbox.phone_number", json!({"text": "555 0101"}))
        .unwrap()
        .unwrap();
    assert_eq!(read, json!({"number": "5550101", "shown": "555 0101"}));
    recent_calls_show_while_the_window_does(&core, &mut ui);
    acts_reach_the_phone(&mut ui, &log);
}

async fn phone_now(bus: &zbus::Connection, changes: Vec<(&str, OwnedValue)>) {
    let iface = bus
        .object_server()
        .interface::<_, Phone>("/org/mars/Inbox")
        .await
        .unwrap();
    let mut phone = iface.get_mut().await;
    phone.linked.extend(dict(changes));
    phone.phone_changed(iface.signal_emitter()).await.unwrap();
}

fn picture_asks(log: &Log) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|line| *line == "ContactPicture 3")
        .count()
}

#[test]
fn a_missing_picture_is_asked_for_while_linked_and_again_once_the_phone_is_back() {
    let bus = Bus::start(BusKind::Session);
    let rt = runtime();
    let log: Log = Arc::default();
    let mut away = phone_with_people_and_calls(&log);
    away.linked.insert("linked".into(), said(false));
    let phone = rt.block_on(serve(&bus.address, away));
    let core = Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", bus.address.as_str())],
    );
    let search = topic::join("inbox.phone_people", &["search", "charlie"]);
    let mut ui = Follow::new(&core, Role::Ui, &[search.as_str(), "inbox.phone"]);
    ui.until(10, "the search", |f| f.ids(&search) == ["3"]);
    assert_eq!(picture_asks(&log), 0);

    rt.block_on(phone_now(&phone, vec![("linked", said(true))]));
    eventually(LONG_WAIT, || picture_asks(&log) == 1);

    rt.block_on(phone_now(&phone, vec![("linked", said(false))]));
    ui.until(10, "the phone away", |f| {
        f.get("inbox.phone")["linked"] == false
    });
    rt.block_on(phone_now(&phone, vec![("linked", said(true))]));
    eventually(LONG_WAIT, || picture_asks(&log) == 2);

    rt.block_on(phone_now(&phone, vec![("pictures", said(2_u64))]));
    eventually(LONG_WAIT, || picture_asks(&log) == 3);
}
