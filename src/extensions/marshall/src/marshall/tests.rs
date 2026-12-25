use mars_ext_accessory::Found;
use serde_json::json;

use super::*;

mod again;
mod battery;
mod end_to_end;
mod equalizer_sets;
mod link;
mod odd_values;
mod sets;
mod view;

const OLD_TONE: &str = "0000aa33-0000-1000-8000-00805f9b34fb";
const NEW_TONE: &str = "00000025-1337-1dea-feed-c0ffee70c0de";
const OLD_STACK: &str = "0000aa2a-0000-1000-8000-00805f9b34fb";
const NEW_NOISE: &str = "00000013-1337-1dea-feed-c0ffee70c0de";
const NEW_TRANSPARENCY: &str = "00000019-1337-1dea-feed-c0ffee70c0de";
const NEW_CANCELLING: &str = "0000001a-1337-1dea-feed-c0ffee70c0de";
const NEW_TWO_BAND: &str = "0000000f-1337-1dea-feed-c0ffee70c0de";
const NEW_EQUALIZER: &str = "00000017-1337-1dea-feed-c0ffee70c0de";
const OLD_EQUALIZER: &str = "0000aa25-0000-1000-8000-00805f9b34fb";
const NEW_CUSTOM_EQ: &str = "00000018-1337-1dea-feed-c0ffee70c0de";
const OLD_CUSTOM_EQ: &str = "0000aa26-0000-1000-8000-00805f9b34fb";
const NEW_PLACEMENT: &str = "0000001e-1337-1dea-feed-c0ffee70c0de";
const OLD_PLACEMENT: &str = "0000aa2c-0000-1000-8000-00805f9b34fb";
const NEW_NIGHT_MODE: &str = "0000001f-1337-1dea-feed-c0ffee70c0de";
const NEW_TOUCH_LOCK: &str = "00000014-1337-1dea-feed-c0ffee70c0de";
const PRESERVATION: &str = "0000002f-1337-1dea-feed-c0ffee70c0de";
const BATTERY: &str = "00002a19-0000-1000-8000-00805f9b34fb";
const RIGHT_BATTERY: &str = "7a573e5d-9330-4d9b-8660-63c33fc50001";
const LEFT_BATTERY: &str = "7a573e5d-9330-4d9b-8660-63c33fc50002";
const CASE_BATTERY: &str = "7a573e5d-9330-4d9b-8660-63c33fc50003";
const FIRMWARE: &str = "00002a26-0000-1000-8000-00805f9b34fb";
const MODEL: &str = "00002a24-0000-1000-8000-00805f9b34fb";

const READ: &str = "r";
const SET: &str = "rw";
const PUSHED: &str = "rwn";
const TOLD: &str = "rn";

const SLOTS_ON_CUSTOM: &[u8] = &[0xff, 3, 1, 0, 1, 0, 1, 7];
const SLOTS_ON_JAZZ: &[u8] = &[0xff, 3, 2, 0, 1, 0, 1, 7];

#[derive(Clone, Copy)]
struct Part {
    uuid: &'static str,
    flags: &'static str,
    value: Option<&'static [u8]>,
}

const fn part(uuid: &'static str, flags: &'static str, value: &'static [u8]) -> Part {
    Part {
        uuid,
        flags,
        value: Some(value),
    }
}

const fn unreadable(uuid: &'static str, flags: &'static str) -> Part {
    Part {
        uuid,
        flags,
        value: None,
    }
}

const SMALL_SPEAKER: &[Part] = &[
    part(OLD_TONE, SET, &[1]),
    part(OLD_STACK, PUSHED, &[0]),
    part(BATTERY, READ, &[80]),
    part(FIRMWARE, READ, b"1.2.3"),
    part(MODEL, READ, b"Small speaker"),
];

const HOME_SPEAKER: &[Part] = &[
    part(NEW_TWO_BAND, PUSHED, &[4, 0xff, 0xff, 0xff, 6, 0, 0, 0]),
    part(NEW_PLACEMENT, SET, &[3]),
    part(OLD_PLACEMENT, SET, &[5]),
    part(NEW_NIGHT_MODE, PUSHED, &[0]),
    part(FIRMWARE, READ, b"7.0"),
];

const HEADPHONES: &[Part] = &[
    part(NEW_NOISE, PUSHED, &[1]),
    part(NEW_CANCELLING, SET, &[70]),
    part(NEW_TRANSPARENCY, SET, &[30]),
    part(NEW_EQUALIZER, PUSHED, SLOTS_ON_CUSTOM),
    part(NEW_CUSTOM_EQ, SET, &[5, 5, 6, 7, 8]),
    part(NEW_TOUCH_LOCK, PUSHED, &[1]),
    part(PRESERVATION, SET, &[0, 0, 2]),
    part(BATTERY, READ, &[55]),
];

const EARBUDS: &[Part] = &[
    part(NEW_NOISE, PUSHED, &[2]),
    part(NEW_TRANSPARENCY, SET, &[40]),
    part(NEW_TOUCH_LOCK, PUSHED, &[0]),
    part(BATTERY, TOLD, &[60]),
    part(RIGHT_BATTERY, TOLD, &[70]),
    part(LEFT_BATTERY, TOLD, &[60]),
    part(CASE_BATTERY, READ, &[90]),
];

fn found(part: &Part) -> Found {
    Found {
        characteristic: part.uuid,
        read: part.flags.contains('r'),
        write: part.flags.contains('w'),
        notify: part.flags.contains('n'),
        repeated: false,
    }
}

fn present(parts: &[Part]) -> Marshall {
    let mut accessory = Marshall::of_product("");
    let found = parts.iter().map(found).collect();
    accessory.received(&Heard::Present(found));
    accessory
}

fn show_page(accessory: &mut Marshall) -> Vec<&'static str> {
    accessory.page_shown();
    owed(accessory)
}

fn read_of(request: Request) -> &'static str {
    let operation = Marshall::framed(request).expect("an operation");
    assert!(!Marshall::never_sent(&operation), "{operation:?}");
    match operation {
        Operation::Read(uuid) => uuid,
        Operation::Write { .. } => panic!("nothing is written unasked: {operation:?}"),
    }
}

fn owed(accessory: &Marshall) -> Vec<&'static str> {
    accessory.to_ask().into_iter().map(read_of).collect()
}

fn hear(accessory: &mut Marshall, uuid: &'static str, value: &[u8]) {
    accessory.received(&Heard::Value {
        characteristic: uuid,
        value: value.to_vec(),
    });
}

fn fail(accessory: &mut Marshall, uuid: &'static str) {
    accessory.received(&Heard::ReadFailed {
        characteristic: uuid,
    });
}

fn answer_once(accessory: &mut Marshall, parts: &[Part]) -> Vec<&'static str> {
    let mut read = Vec::new();
    for request in accessory.to_ask() {
        let uuid = read_of(request);
        let part = parts.iter().find(|part| part.uuid == uuid);
        let part = part.expect("a read of something the device has");
        accessory.sent(request);
        match part.value {
            Some(value) => hear(accessory, uuid, value),
            None => fail(accessory, uuid),
        }
        read.push(uuid);
    }
    read
}

fn answer(accessory: &mut Marshall, parts: &[Part]) -> Vec<&'static str> {
    let mut read = Vec::new();
    loop {
        let once = answer_once(accessory, parts);
        if once.is_empty() {
            return read;
        }
        read.extend(once);
    }
}

fn ready(parts: &[Part]) -> Marshall {
    let mut accessory = present(parts);
    answer(&mut accessory, parts);
    assert_eq!(accessory.view()["link"], "ready");
    accessory
}

fn with(parts: &[Part], changed: Part) -> Vec<Part> {
    let mut parts = parts.to_vec();
    match parts.iter_mut().find(|part| part.uuid == changed.uuid) {
        Some(part) => *part = changed,
        None => parts.push(changed),
    }
    parts
}

fn set(accessory: &Marshall, word: &str, value: &Value) -> Result<Request, Refused> {
    let control = Marshall::control(word).expect("a control");
    accessory.set_request(control, value)
}

fn write(uuid: &'static str, value: &[u8]) -> Operation {
    Operation::Write {
        characteristic: uuid,
        value: value.to_vec(),
    }
}

fn apply(accessory: &mut Marshall, word: &str, value: &Value) -> Operation {
    let request = set(accessory, word, value).expect("a request");
    let operation = Marshall::framed(request).expect("an operation");
    assert!(!Marshall::never_sent(&operation), "{operation:?}");
    accessory.sent(request);
    operation
}

fn bad(control: &'static str, takes: &str) -> Refused {
    Refused::BadValue {
        control,
        takes: takes.to_string(),
    }
}

fn choice(chosen: &str, options: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = options
        .iter()
        .map(|(key, name)| json!({"key": key, "name": name}))
        .collect();
    json!({"chosen": chosen, "options": options})
}

fn tones(chosen: &str) -> Value {
    let options = [
        ("marshall", "Marshall"),
        ("push", "Push"),
        ("voice", "Voice"),
    ];
    choice(chosen, &options)
}

fn battery(single: Option<u8>) -> Value {
    json!({"single": single, "left": null, "right": null, "case": null})
}

fn not_charging() -> Value {
    json!({"single": false, "left": false, "right": false, "case": false})
}

fn line(key: &str, name: &str, value: &str) -> Value {
    json!({"key": key, "name": name, "value": value})
}

fn band(control: &str, name: &str, value: u8) -> Value {
    json!({"control": control, "name": name, "value": value, "max": 10})
}
