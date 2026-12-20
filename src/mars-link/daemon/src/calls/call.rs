use std::collections::HashMap;
use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value as Variant;

const LONGEST_KEY: usize = 512;
const LONGEST_NAME: usize = 300;
const LONGEST_NUMBER: usize = 64;
const UNKNOWN_CALLER: &str = "Unknown";
const ANSWER: &str = "answer";
const DECLINE: &str = "decline";
const HANG_UP: &str = "hang_up";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Ringing,
    Active,
}

impl Phase {
    fn read(word: &str) -> Option<Self> {
        match word {
            "ringing" => Some(Self::Ringing),
            "active" => Some(Self::Active),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Ringing => "ringing",
            Self::Active => "active",
        }
    }
}

#[derive(Deserialize)]
struct Told {
    key: String,
    state: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    number: Option<String>,
    #[serde(default)]
    video: bool,
    #[serde(default)]
    since: Option<u64>,
    #[serde(default)]
    can: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DeviceCall {
    pub(super) key: String,
    pub(super) phase: Phase,
    pub(super) name: String,
    pub(super) number: String,
    pub(super) video: bool,
    pub(super) since_s: i64,
    since_told: bool,
    can: Vec<String>,
    pub(super) note: Option<&'static str>,
}

impl DeviceCall {
    pub(super) fn read(body: &Value, now_s: i64) -> Option<Self> {
        let told = Told::deserialize(body).ok()?;
        if told.key.is_empty() || told.key.len() > LONGEST_KEY {
            return None;
        }
        let phase = Phase::read(&told.state)?;
        let number = clipped(&told.number.unwrap_or_default(), LONGEST_NUMBER);
        let mut name = clipped(&told.name, LONGEST_NAME);
        if name.is_empty() {
            name = if number.is_empty() {
                UNKNOWN_CALLER.to_owned()
            } else {
                number.clone()
            };
        }
        let since_s = told
            .since
            .and_then(|ms| i64::try_from(ms / 1000).ok())
            .unwrap_or(now_s);
        Some(Self {
            key: told.key,
            phase,
            name,
            number,
            video: told.video,
            since_s,
            since_told: told.since.is_some(),
            can: told.can,
            note: None,
        })
    }

    pub(super) fn keeping_clock_of(mut self, before: Option<&Self>) -> Self {
        if let Some(before) = before
            && before.key == self.key
            && before.phase == Phase::Active
            && self.phase == Phase::Active
            && !self.since_told
        {
            self.since_s = before.since_s;
        }
        self
    }

    pub(super) fn can(&self, what: &str) -> bool {
        self.can.iter().any(|can| can == what)
    }

    pub(super) fn answer_press(&self) -> Option<&'static str> {
        (self.phase == Phase::Ringing && self.can(ANSWER)).then_some(ANSWER)
    }

    pub(super) fn hang_up_press(&self) -> &'static str {
        match self.phase {
            Phase::Ringing => DECLINE,
            Phase::Active => HANG_UP,
        }
    }

    pub(super) fn dict(&self) -> HashMap<String, OwnedValue> {
        let ringing = self.phase == Phase::Ringing;
        let mut fields: Vec<(&str, Variant)> = vec![
            ("id", self.key.clone().into()),
            ("state", self.phase.word().into()),
            ("name", self.name.clone().into()),
            ("line", self.number.clone().into()),
            ("since", self.since_s.into()),
            ("video", self.video.into()),
            ("phone", true.into()),
            ("answer", self.answer_press().is_some().into()),
            (
                "decline",
                (ringing && (self.can(DECLINE) || self.can(HANG_UP))).into(),
            ),
            ("hang_up", (!ringing && self.can(HANG_UP)).into()),
        ];
        if let Some(note) = self.note {
            fields.push(("note", note.into()));
        }
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), value.try_into_owned().ok()?)))
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct View {
    pub(super) call: Option<DeviceCall>,
    pub(super) account: String,
}

struct Slot {
    call: DeviceCall,
    device_name: String,
    order: u64,
}

type SlotKey = (String, String);

#[derive(Default)]
pub(super) struct Held {
    slots: HashMap<SlotKey, Slot>,
    counter: u64,
}

impl Held {
    pub(super) fn heard(&mut self, device: &str, device_name: &str, call: DeviceCall) {
        self.counter += 1;
        let at = (device.to_owned(), call.key.clone());
        let call = call.keeping_clock_of(self.slots.get(&at).map(|slot| &slot.call));
        self.slots.insert(
            at,
            Slot {
                call,
                device_name: device_name.to_owned(),
                order: self.counter,
            },
        );
    }

    pub(super) fn ended(&mut self, device: &str, key: &str) {
        self.slots.remove(&(device.to_owned(), key.to_owned()));
    }

    pub(super) fn keep_only(&mut self, device: &str, keys: &HashSet<String>) {
        self.slots
            .retain(|(owner, key), _| owner != device || keys.contains(key));
    }

    pub(super) fn noted(&mut self, device: &str, key: &str, note: &'static str) {
        if let Some(slot) = self.slots.get_mut(&(device.to_owned(), key.to_owned())) {
            slot.call.note = Some(note);
        }
    }

    pub(super) fn drop_device(&mut self, device: &str) {
        self.slots.retain(|(owner, _), _| owner != device);
    }

    pub(super) fn keep_linked(&mut self, linked: &HashSet<String>) {
        self.slots.retain(|(device, _), _| linked.contains(device));
    }

    pub(super) fn shown(&self) -> Option<(&str, &DeviceCall, &str)> {
        self.slots
            .iter()
            .max_by_key(|(_, slot)| (slot.call.phase == Phase::Ringing, slot.order))
            .map(|((device, _), slot)| (device.as_str(), &slot.call, slot.device_name.as_str()))
    }

    pub(super) fn view(&self) -> View {
        match self.shown() {
            Some((_, call, device_name)) => View {
                call: Some(call.clone()),
                account: device_name.to_owned(),
            },
            None => View::default(),
        }
    }
}

fn clipped(text: &str, most_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(most_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn told() -> Value {
        json!({
            "key": "0|com.example.incall|1",
            "state": "ringing",
            "name": "Alice",
            "number": "+15550100",
            "video": false,
            "can": ["answer", "decline"],
        })
    }

    #[test]
    fn a_ringing_call_reads() {
        let call = DeviceCall::read(&told(), 100).unwrap();
        assert_eq!(call.phase, Phase::Ringing);
        assert_eq!(call.name, "Alice");
        assert_eq!(call.number, "+15550100");
        assert_eq!(call.since_s, 100);
        assert_eq!(call.answer_press(), Some("answer"));
        assert_eq!(call.hang_up_press(), "decline");
    }

    #[test]
    fn bad_calls_are_dropped_and_long_words_cut() {
        let mut body = told();
        body["state"] = json!("calling");
        assert!(DeviceCall::read(&body, 0).is_none());
        let mut body = told();
        body["key"] = json!("");
        assert!(DeviceCall::read(&body, 0).is_none());
        let mut body = told();
        body["name"] = json!("n".repeat(900));
        body["number"] = json!("1".repeat(200));
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.name.chars().count(), LONGEST_NAME);
        assert_eq!(call.number.chars().count(), LONGEST_NUMBER);
        assert!(DeviceCall::read(&json!({"key": 5, "state": "active"}), 0).is_none());
    }

    #[test]
    fn a_call_without_a_name_is_called_by_its_number_or_unknown() {
        let call = DeviceCall::read(&json!({"key": "k", "state": "active", "number": "123"}), 0);
        assert_eq!(call.unwrap().name, "123");
        let call = DeviceCall::read(&json!({"key": "k", "state": "active"}), 0);
        assert_eq!(call.unwrap().name, UNKNOWN_CALLER);
    }

    #[test]
    fn a_ringing_call_that_only_hangs_up_hides_answer_and_shows_decline() {
        let mut body = told();
        body["can"] = json!(["hang_up"]);
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.answer_press(), None);
        assert_eq!(call.hang_up_press(), "decline");
        let dict = call.dict();
        assert!(!bool::try_from(dict["answer"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn an_active_call_hangs_up() {
        let body = json!({"key": "k", "state": "active", "can": ["hang_up"], "video": true});
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.hang_up_press(), "hang_up");
        let dict = call.dict();
        assert!(bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["video"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn the_dict_carries_what_the_card_reads() {
        let dict = DeviceCall::read(&told(), 100).unwrap().dict();
        assert_eq!(
            String::try_from(dict["id"].try_clone().unwrap()).unwrap(),
            "0|com.example.incall|1"
        );
        assert_eq!(
            String::try_from(dict["state"].try_clone().unwrap()).unwrap(),
            "ringing"
        );
        assert_eq!(
            String::try_from(dict["line"].try_clone().unwrap()).unwrap(),
            "+15550100"
        );
        assert_eq!(
            i64::try_from(dict["since"].try_clone().unwrap()).unwrap(),
            100
        );
        assert!(bool::try_from(dict["phone"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["video"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["answer"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn an_active_call_keeps_its_clock_when_told_again_without_one() {
        let mut held = Held::default();
        let active = json!({"key": "k", "state": "active", "name": "A"});
        held.heard("d", "Phone", DeviceCall::read(&active, 10).unwrap());
        held.heard("d", "Phone", DeviceCall::read(&active, 50).unwrap());
        assert_eq!(held.view().call.unwrap().since_s, 10);
    }

    #[test]
    fn a_device_holds_several_calls_and_the_ringing_one_shows() {
        let mut held = Held::default();
        let active = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert_eq!(held.view().call.unwrap().name, "Alice");
        held.ended("one", "0|com.example.incall|1");
        assert_eq!(held.view().call.unwrap().key, "a");
        held.ended("one", "a");
        assert_eq!(held.view(), View::default());
    }

    #[test]
    fn a_full_set_from_a_device_drops_the_calls_it_no_longer_lists() {
        let mut held = Held::default();
        let active = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        held.heard("two", "Tab", DeviceCall::read(&active, 0).unwrap());
        held.keep_only("one", &HashSet::from(["a".to_owned()]));
        assert_eq!(held.view().call.unwrap().name, "A");
        held.ended("two", "a");
        assert_eq!(held.view().account, "Pixel");
    }

    #[test]
    fn a_note_shows_in_the_dict_until_the_next_call_packet() {
        let mut held = Held::default();
        held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
        held.noted("d", "other", "no_answer");
        assert!(held.view().call.unwrap().note.is_none());
        held.noted("d", "0|com.example.incall|1", "open_here");
        let dict = held.view().call.unwrap().dict();
        assert_eq!(
            String::try_from(dict["note"].try_clone().unwrap()).unwrap(),
            "open_here"
        );
        held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
        assert!(!held.view().call.unwrap().dict().contains_key("note"));
    }

    #[test]
    fn a_device_that_unlinks_or_is_forgotten_loses_its_call() {
        let mut held = Held::default();
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        held.heard("two", "Tab", DeviceCall::read(&told(), 0).unwrap());
        held.keep_linked(&HashSet::from(["two".to_owned()]));
        assert_eq!(held.view().account, "Tab");
        held.drop_device("two");
        assert_eq!(held.view(), View::default());
    }
}
