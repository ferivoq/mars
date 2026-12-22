use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value as Variant;

use super::errand::Errand;
use crate::text::clipped;

const LONGEST_KEY: usize = 512;
const LONGEST_NAME: usize = 300;
pub(super) const LONGEST_NUMBER: usize = 80;
const LONGEST_STATUS: usize = 80;
const LONGEST_PLACE_KEY: usize = 64;
pub(super) const PLACE_PREFIX: &str = "place:";
const UNKNOWN_CALLER: &str = "Unknown";
pub(super) const ANSWER: &str = "answer";
const DECLINE: &str = "decline";
const HANG_UP: &str = "hang_up";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Ringing,
    Calling,
    Active,
    Ended,
}

impl Phase {
    fn read(word: &str) -> Option<Self> {
        match word {
            "ringing" => Some(Self::Ringing),
            "calling" => Some(Self::Calling),
            "active" => Some(Self::Active),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Ringing => "ringing",
            Self::Calling => "calling",
            Self::Active => "active",
            Self::Ended => "ended",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Own {
    pub(super) offers: Offers,
    pub(super) here: Option<Mic>,
    pub(super) errand: Option<Errand>,
    pub(super) idle: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Offers {
    pub(super) answer: bool,
    pub(super) ends: bool,
    pub(super) bring: bool,
}

impl Own {
    pub(super) fn answering(self) -> bool {
        self.errand == Some(Errand::Answer)
    }

    pub(super) fn taking(self) -> bool {
        matches!(self.errand, Some(Errand::Answer | Errand::Bring))
    }

    pub(super) fn to_phone(self) -> bool {
        self.here.is_some() && self.idle
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    Phones,
    Ours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mic {
    Live,
    Muted,
}

impl Mic {
    pub(super) fn of(muted: bool) -> Self {
        if muted { Self::Muted } else { Self::Live }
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
    hands_free: bool,
    #[serde(default)]
    since: Option<u64>,
    #[serde(default)]
    can: Vec<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    placed: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DeviceCall {
    pub(super) key: String,
    pub(super) phase: Phase,
    pub(super) name: String,
    pub(super) number: String,
    pub(super) video: bool,
    pub(super) hands_free: bool,
    pub(super) since_s: i64,
    clock: Clock,
    can: Vec<String>,
    status: String,
    pub(super) note: Option<String>,
    pub(super) placed: Option<String>,
    pub(super) alerting: bool,
    pub(super) sim: String,
    pub(super) sim_id: String,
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
            hands_free: told.hands_free,
            since_s,
            clock: if told.since.is_some() {
                Clock::Phones
            } else {
                Clock::Ours
            },
            can: told.can,
            status: clipped(&told.status, LONGEST_STATUS),
            note: None,
            placed: told
                .placed
                .filter(|key| key.starts_with(PLACE_PREFIX) && key.len() <= LONGEST_PLACE_KEY),
            alerting: false,
            sim: String::new(),
            sim_id: String::new(),
        })
    }

    pub(super) fn placing(key: String, name: &str, number: &str, now_s: i64) -> Self {
        Self {
            key,
            phase: Phase::Calling,
            name: if name.is_empty() { number } else { name }.to_owned(),
            number: number.to_owned(),
            video: false,
            hands_free: true,
            since_s: now_s,
            clock: Clock::Ours,
            can: vec![HANG_UP.to_owned()],
            status: String::new(),
            note: None,
            placed: None,
            alerting: false,
            sim: String::new(),
            sim_id: String::new(),
        }
    }

    pub(super) fn is_placeholder(&self) -> bool {
        self.key.starts_with(PLACE_PREFIX)
    }

    pub(super) fn ended(&self, words: String) -> Self {
        Self {
            phase: Phase::Ended,
            alerting: false,
            status: String::new(),
            note: Some(words),
            ..self.clone()
        }
    }

    pub(super) fn connected(&mut self, now_s: i64) {
        if self.phase != Phase::Active {
            self.phase = Phase::Active;
            self.since_s = now_s;
            self.clock = Clock::Ours;
        }
        self.alerting = false;
    }

    pub(super) fn keeping_what_is_known(mut self, before: Option<&Self>) -> Self {
        if let Some(before) = before.filter(|before| before.key == self.key) {
            self.keep_connected(before);
        }
        self
    }

    pub(super) fn keep_connected(&mut self, before: &Self) {
        if before.phase != Phase::Active {
            return;
        }
        if self.phase == Phase::Calling {
            self.connected(before.since_s);
        } else if self.phase == Phase::Active && self.clock == Clock::Ours {
            self.since_s = before.since_s;
        }
    }

    pub(super) fn can(&self, what: &str) -> bool {
        self.can.iter().any(|can| can == what)
    }

    pub(super) fn answered(&self, now_s: i64) -> Self {
        Self {
            phase: Phase::Active,
            since_s: now_s,
            clock: Clock::Ours,
            status: String::new(),
            note: None,
            ..self.clone()
        }
    }

    pub(super) fn take_caller(&mut self, told: &Self) {
        self.name.clone_from(&told.name);
        self.number.clone_from(&told.number);
        self.video = told.video;
    }

    pub(super) fn keep_dialed(&mut self, dialed: &Self) {
        if self.is_unnamed() {
            self.name.clone_from(&dialed.name);
        }
        if self.number.is_empty() {
            self.number.clone_from(&dialed.number);
        }
    }

    fn is_unnamed(&self) -> bool {
        self.name == UNKNOWN_CALLER || self.name == self.number
    }

    pub(super) fn answer_shows(&self, hands_free_ready: bool) -> bool {
        self.phase == Phase::Ringing && self.hands_free && hands_free_ready
    }

    pub(super) fn bring_shows(&self, hands_free_ready: bool) -> bool {
        self.phase == Phase::Active && self.hands_free && hands_free_ready
    }

    pub(super) fn ends_hands_free(&self, hands_free_ready: bool) -> bool {
        self.hands_free && hands_free_ready
    }

    pub(super) fn hang_up_press(&self) -> &'static str {
        match self.phase {
            Phase::Ringing => DECLINE,
            Phase::Calling | Phase::Active | Phase::Ended => HANG_UP,
        }
    }

    pub(super) fn dict(&self, own: Own) -> HashMap<String, OwnedValue> {
        let ringing = self.phase == Phase::Ringing;
        let calling = self.phase == Phase::Calling;
        let ended = self.phase == Phase::Ended;
        let mut fields: Vec<(&str, Variant)> = vec![
            ("id", self.key.clone().into()),
            ("state", self.phase.word().into()),
            ("name", self.name.clone().into()),
            ("line", self.number.clone().into()),
            ("since", self.since_s.into()),
            ("video", self.video.into()),
            ("phone", true.into()),
            ("answer", own.offers.answer.into()),
            ("here", own.here.is_some().into()),
            ("muted", (own.here == Some(Mic::Muted)).into()),
            ("taking", own.taking().into()),
            ("ending", (own.errand == Some(Errand::End)).into()),
            (
                "decline",
                (ringing && (own.offers.ends || self.can(DECLINE) || self.can(HANG_UP))).into(),
            ),
            (
                "hang_up",
                (!ringing
                    && !ended
                    && (calling || own.here.is_some() || own.offers.ends || self.can(HANG_UP)))
                .into(),
            ),
            ("alerting", (calling && self.alerting).into()),
            ("keypad", own.here.is_some().into()),
            ("to_phone", own.to_phone().into()),
            ("bring_here", own.offers.bring.into()),
        ];
        if ended {
            fields.push(("close", true.into()));
            fields.push(("again", (!self.number.is_empty()).into()));
        }
        if !self.sim.is_empty() {
            fields.push(("sim", self.sim.clone().into()));
        }
        if !self.sim_id.is_empty() {
            fields.push(("sim_id", self.sim_id.clone().into()));
        }
        if self.phase == Phase::Active && own.here.is_none() && !self.status.is_empty() {
            fields.push(("status", self.status.clone().into()));
        }
        if let Some(note) = &self.note {
            fields.push(("note", note.clone().into()));
        }
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), value.try_into_owned().ok()?)))
            .collect()
    }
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
            "hands_free": true,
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
        assert_eq!(call.hang_up_press(), "decline");
    }

    #[test]
    fn bad_calls_are_dropped_and_long_words_cut() {
        let mut body = told();
        body["state"] = json!("dialing");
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
    fn a_ringing_call_that_only_hangs_up_shows_decline_and_no_answer_of_its_own() {
        let mut body = told();
        body["can"] = json!(["hang_up"]);
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.hang_up_press(), "decline");
        let dict = call.dict(Own::default());
        assert!(!bool::try_from(dict["answer"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn an_active_call_hangs_up() {
        let body = json!({"key": "k", "state": "active", "can": ["hang_up"], "video": true});
        let call = DeviceCall::read(&body, 0).unwrap();
        assert_eq!(call.hang_up_press(), "hang_up");
        let dict = call.dict(Own::default());
        assert!(bool::try_from(dict["hang_up"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(dict["decline"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(dict["video"].try_clone().unwrap()).unwrap());
    }

    #[test]
    fn the_phones_own_words_for_an_active_call_show_until_it_is_here() {
        let body = json!({"key": "k", "state": "active", "status": "Direct voicemail\n"});
        let call = DeviceCall::read(&body, 0).unwrap();
        let dict = call.dict(Own::default());
        assert_eq!(
            String::try_from(dict["status"].try_clone().unwrap()).unwrap(),
            "Direct voicemail"
        );
        let here = Own {
            here: Some(Mic::Live),
            ..Own::default()
        };
        assert!(!call.dict(here).contains_key("status"));
        assert!(!call.answered(5).dict(Own::default()).contains_key("status"));
        let mut ringing = told();
        ringing["status"] = json!("Incoming call");
        let dict = DeviceCall::read(&ringing, 0).unwrap().dict(Own::default());
        assert!(!dict.contains_key("status"));
    }

    #[test]
    fn the_dict_carries_what_the_card_reads() {
        let own = Own {
            offers: Offers {
                answer: true,
                ..Offers::default()
            },
            ..Own::default()
        };
        let dict = DeviceCall::read(&told(), 100).unwrap().dict(own);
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
    fn an_answered_call_is_active_from_now_and_keeps_who_called() {
        let call = DeviceCall::read(&told(), 5).unwrap().answered(90);
        assert_eq!(call.phase, Phase::Active);
        assert_eq!(call.since_s, 90);
        assert_eq!(call.name, "Alice");
        assert_eq!(call.key, "0|com.example.incall|1");
    }

    #[test]
    fn a_connected_call_the_phone_still_says_is_calling_stays_connected() {
        let calling = json!({"key": "k", "state": "calling", "name": "Alice"});
        let mut before = DeviceCall::read(&calling, 5).unwrap();
        before.connected(20);
        let told = DeviceCall::read(&calling, 30).unwrap();
        let kept = told.clone().keeping_what_is_known(Some(&before));
        assert_eq!((kept.phase, kept.since_s), (Phase::Active, 20));
        let first = DeviceCall::read(&calling, 5).unwrap();
        assert_eq!(
            told.keeping_what_is_known(Some(&first)).phase,
            Phase::Calling
        );
    }

    #[test]
    fn a_call_here_takes_the_caller_the_phone_names_later() {
        let unnamed = json!({"key": "k", "state": "ringing"});
        let mut here = DeviceCall::read(&unnamed, 5).unwrap().answered(90);
        here.take_caller(&DeviceCall::read(&told(), 6).unwrap());
        assert_eq!(here.name, "Alice");
        assert_eq!(here.number, "+15550100");
        assert_eq!(here.phase, Phase::Active);
        assert_eq!(here.since_s, 90);
    }

    #[test]
    fn answer_shows_only_for_a_ringing_call_whose_phone_can_take_hands_free() {
        let ringing = DeviceCall::read(&told(), 0).unwrap();
        assert!(ringing.answer_shows(true));
        assert!(!ringing.answer_shows(false));
        let active = json!({"key": "k", "state": "active", "can": ["hang_up"]});
        assert!(!DeviceCall::read(&active, 0).unwrap().answer_shows(true));
        let mut aside = told();
        aside.as_object_mut().unwrap().remove("hands_free");
        assert!(!DeviceCall::read(&aside, 0).unwrap().answer_shows(true));
    }

    #[test]
    fn a_call_here_carries_here_and_muted_and_can_always_hang_up() {
        let active = json!({"key": "k", "state": "active"});
        let call = DeviceCall::read(&active, 0).unwrap();
        let there = call.dict(Own::default());
        assert!(!bool::try_from(there["hang_up"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(there["here"].try_clone().unwrap()).unwrap());
        let own = Own {
            here: Some(Mic::Muted),
            ..Own::default()
        };
        let here = call.dict(own);
        assert!(bool::try_from(here["hang_up"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(here["here"].try_clone().unwrap()).unwrap());
        assert!(bool::try_from(here["muted"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(here["answer"].try_clone().unwrap()).unwrap());
    }

    fn flag(dict: &HashMap<String, OwnedValue>, key: &str) -> bool {
        bool::try_from(dict[key].try_clone().unwrap()).unwrap()
    }

    fn word(dict: &HashMap<String, OwnedValue>, key: &str) -> String {
        String::try_from(dict[key].try_clone().unwrap()).unwrap()
    }

    #[test]
    fn a_calling_call_reads_with_the_place_it_belongs_to() {
        let body =
            json!({"key": "k", "state": "calling", "number": "5550100", "placed": "place:3"});
        let call = DeviceCall::read(&body, 7).unwrap();
        assert_eq!(call.phase, Phase::Calling);
        assert_eq!(call.placed.as_deref(), Some("place:3"));
        assert_eq!(call.hang_up_press(), "hang_up");
        let mut body = body;
        body["placed"] = json!("0|com.example.incall|1");
        assert!(DeviceCall::read(&body, 7).unwrap().placed.is_none());
        body["placed"] = json!(format!("place:{}", "9".repeat(80)));
        assert!(DeviceCall::read(&body, 7).unwrap().placed.is_none());
    }

    #[test]
    fn a_calling_call_can_always_be_cancelled_and_says_when_it_rings() {
        let mut call = DeviceCall::placing("place:1".to_owned(), "", "5550100", 3);
        assert!(call.is_placeholder());
        assert_eq!(call.name, "5550100");
        let dict = call.dict(Own::default());
        assert_eq!(word(&dict, "state"), "calling");
        assert!(flag(&dict, "hang_up"));
        assert!(!flag(&dict, "decline"));
        assert!(!flag(&dict, "alerting"));
        assert!(!flag(&dict, "keypad"));
        assert!(!dict.contains_key("close"));
        call.alerting = true;
        assert!(flag(&call.dict(Own::default()), "alerting"));
        call.connected(9);
        assert_eq!(call.phase, Phase::Active);
        assert_eq!(call.since_s, 9);
        assert!(!flag(&call.dict(Own::default()), "alerting"));
        call.connected(20);
        assert_eq!(call.since_s, 9);
    }

    #[test]
    fn an_ended_call_offers_close_and_call_again_with_its_words_and_sim() {
        let mut call = DeviceCall::placing("place:1".to_owned(), "Bob", "5550101", 3);
        call.sim = "Carrier B".to_owned();
        call.sim_id = "2".to_owned();
        let dict = call.ended("No answer".to_owned()).dict(Own::default());
        assert_eq!(word(&dict, "state"), "ended");
        assert_eq!(word(&dict, "note"), "No answer");
        assert_eq!(word(&dict, "sim"), "Carrier B");
        assert_eq!(word(&dict, "sim_id"), "2");
        assert!(flag(&dict, "close"));
        assert!(flag(&dict, "again"));
        assert!(!flag(&dict, "hang_up"));
        let unnumbered = DeviceCall::placing("place:2".to_owned(), "Bob", "", 3);
        assert!(!flag(
            &unnumbered.ended(String::new()).dict(Own::default()),
            "again"
        ));
    }

    #[test]
    fn a_call_here_offers_the_keypad() {
        let call = DeviceCall::read(&json!({"key": "k", "state": "active"}), 0).unwrap();
        let own = Own {
            here: Some(Mic::Live),
            ..Own::default()
        };
        assert!(flag(&call.dict(own), "keypad"));
    }

    #[test]
    fn a_call_here_goes_to_the_phone_only_when_idle_and_one_on_the_phone_comes_here_when_asked() {
        let call = DeviceCall::read(&json!({"key": "k", "state": "active"}), 0).unwrap();
        let here = Own {
            here: Some(Mic::Live),
            ..Own::default()
        };
        assert!(!flag(&call.dict(here), "to_phone"));
        let idle = Own { idle: true, ..here };
        assert!(flag(&call.dict(idle), "to_phone"));
        assert!(!flag(&call.dict(idle), "bring_here"));
        let there = Own {
            offers: Offers {
                bring: true,
                ..Offers::default()
            },
            idle: true,
            ..Own::default()
        };
        assert!(flag(&call.dict(there), "bring_here"));
        assert!(!flag(&call.dict(there), "to_phone"));
        let bringing = Own {
            errand: Some(Errand::Bring),
            ..Own::default()
        };
        assert!(flag(&call.dict(bringing), "taking"));
    }

    #[test]
    fn only_an_active_hands_free_call_of_a_ready_phone_can_come_here() {
        let body = json!({"key": "k", "state": "active", "hands_free": true});
        let call = DeviceCall::read(&body, 0).unwrap();
        assert!(call.bring_shows(true));
        assert!(!call.bring_shows(false));
        let ringing = json!({"key": "k", "state": "ringing", "hands_free": true});
        assert!(!DeviceCall::read(&ringing, 0).unwrap().bring_shows(true));
        let phone_only = json!({"key": "k", "state": "active"});
        assert!(!DeviceCall::read(&phone_only, 0).unwrap().bring_shows(true));
    }
}
