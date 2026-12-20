use std::collections::HashMap;
use std::collections::HashSet;

use zbus::zvariant::OwnedValue;

use super::call::DeviceCall;
use super::call::Mic;
use super::call::Own;
use super::call::Phase;
use super::hands_free::Here;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct View {
    pub(super) call: Option<DeviceCall>,
    pub(super) account: String,
    pub(super) own: Own,
}

impl View {
    pub(super) fn dict(&self) -> HashMap<String, OwnedValue> {
        self.call
            .as_ref()
            .map(|call| call.dict(self.own))
            .unwrap_or_default()
    }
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

    pub(super) fn active_key(&self, device: &str) -> Option<String> {
        self.slots
            .iter()
            .filter(|((owner, _), slot)| owner == device && slot.call.phase == Phase::Active)
            .max_by_key(|(_, slot)| slot.order)
            .map(|((_, key), _)| key.clone())
    }

    pub(super) fn has_key(&self, device: &str, key: &str) -> bool {
        self.slots
            .contains_key(&(device.to_owned(), key.to_owned()))
    }

    pub(super) fn has_call(&self, device: &str) -> bool {
        self.slots.keys().any(|(owner, _)| owner == device)
    }

    fn has_active(&self, device: &str) -> bool {
        self.slots
            .iter()
            .any(|((owner, _), slot)| owner == device && slot.call.phase == Phase::Active)
    }

    pub(super) fn view(&self, mine: &Mine, here: Option<&Here>) -> View {
        let Some((device, call, device_name)) = self.shown() else {
            return here.map_or_else(View::default, |here| View {
                call: Some(here.call.clone()),
                account: here.device_name.clone(),
                own: Own {
                    answer: false,
                    here: Some(Mic::of(here.muted)),
                    taking: mine.taking,
                },
            });
        };
        let here_now = here.filter(|here| here.device == device && here.key == call.key);
        let free = here.is_none() && !mine.taking && !self.has_active(device);
        View {
            call: Some(here_now.map_or_else(|| call.clone(), |here| here.call.clone())),
            account: device_name.to_owned(),
            own: Own {
                answer: call.answer_shows(free && (mine.ready)(device)),
                here: here_now.map(|here| Mic::of(here.muted)),
                taking: mine.taking,
            },
        }
    }
}

pub(super) struct Mine<'a> {
    pub(super) ready: &'a dyn Fn(&str) -> bool,
    pub(super) taking: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use serde_json::json;

    use super::super::lines::Found;
    use super::*;

    fn told() -> Value {
        json!({
            "key": "0|com.example.incall|1",
            "state": "ringing",
            "name": "Alice",
            "number": "+15550100",
            "cellular": true,
            "can": ["decline"],
        })
    }

    fn plain(held: &Held) -> View {
        held.view(
            &Mine {
                ready: &|_| false,
                taking: false,
            },
            None,
        )
    }

    fn ready(device: &str) -> bool {
        device == "one"
    }

    fn mine(taking: bool) -> Mine<'static> {
        Mine {
            ready: &ready,
            taking,
        }
    }

    fn here(device: &str, key: &str) -> Here {
        Here {
            device: device.to_owned(),
            device_name: "Pixel".to_owned(),
            key: key.to_owned(),
            call: DeviceCall::read(&told(), 0).unwrap().answered(1),
            address: "40:DE:00:00:00:01".to_owned(),
            found: Found {
                gateway: "/t/ag1".to_owned(),
                call: "/t/ag1/call1".to_owned(),
                waiting: false,
            },
            muted: true,
            connected: true,
            generation: 1,
            watcher: None,
        }
    }

    #[test]
    fn an_active_call_keeps_its_clock_when_told_again_without_one() {
        let mut held = Held::default();
        let active = json!({"key": "k", "state": "active", "name": "A"});
        held.heard("d", "Phone", DeviceCall::read(&active, 10).unwrap());
        held.heard("d", "Phone", DeviceCall::read(&active, 50).unwrap());
        assert_eq!(plain(&held).call.unwrap().since_s, 10);
    }

    #[test]
    fn a_device_holds_several_calls_and_the_ringing_one_shows() {
        let mut held = Held::default();
        let active = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert_eq!(plain(&held).call.unwrap().name, "Alice");
        held.ended("one", "0|com.example.incall|1");
        assert_eq!(plain(&held).call.unwrap().key, "a");
        held.ended("one", "a");
        assert_eq!(plain(&held), View::default());
    }

    #[test]
    fn a_full_set_from_a_device_drops_the_calls_it_no_longer_lists() {
        let mut held = Held::default();
        let active = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        held.heard("two", "Tab", DeviceCall::read(&active, 0).unwrap());
        held.keep_only("one", &HashSet::from(["a".to_owned()]));
        assert_eq!(plain(&held).call.unwrap().name, "A");
        held.ended("two", "a");
        assert_eq!(plain(&held).account, "Pixel");
    }

    #[test]
    fn a_note_shows_in_the_dict_until_the_next_call_packet() {
        let mut held = Held::default();
        held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
        held.noted("d", "other", "no_answer");
        assert!(plain(&held).call.unwrap().note.is_none());
        held.noted("d", "0|com.example.incall|1", "open_here");
        let dict = plain(&held).dict();
        assert_eq!(
            String::try_from(dict["note"].try_clone().unwrap()).unwrap(),
            "open_here"
        );
        held.heard("d", "Phone", DeviceCall::read(&told(), 0).unwrap());
        assert!(!plain(&held).dict().contains_key("note"));
    }

    #[test]
    fn a_device_that_unlinks_or_is_forgotten_loses_its_call() {
        let mut held = Held::default();
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        held.heard("two", "Tab", DeviceCall::read(&told(), 0).unwrap());
        held.keep_linked(&HashSet::from(["two".to_owned()]));
        assert_eq!(plain(&held).account, "Tab");
        held.drop_device("two");
        assert_eq!(plain(&held), View::default());
    }

    #[test]
    fn answer_shows_for_a_ringing_call_of_a_phone_that_is_ready() {
        let mut held = Held::default();
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert!(held.view(&mine(false), None).own.answer);
        assert!(!plain(&held).own.answer);
        assert!(!held.view(&mine(true), None).own.answer);
        assert!(held.view(&mine(true), None).own.taking);
        held.heard("two", "Tab", DeviceCall::read(&told(), 0).unwrap());
        let shown = held.view(&mine(false), None);
        assert_eq!(shown.account, "Tab");
        assert!(!shown.own.answer);
    }

    #[test]
    fn a_second_ringing_call_cannot_be_answered_while_one_is_here_and_is_not_here_itself() {
        let mut held = Held::default();
        let first = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&first, 0).unwrap());
        let taken = here("one", "a");
        let view = held.view(&mine(false), Some(&taken));
        assert!(view.own.here.is_some());
        assert_eq!(view.call.as_ref().unwrap().phase, Phase::Active);
        assert_eq!(view.call.as_ref().unwrap().since_s, 1);
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        let view = held.view(&mine(false), Some(&taken));
        assert_eq!(view.call.as_ref().unwrap().name, "Alice");
        assert!(view.own.here.is_none());
        assert!(!view.own.answer);
    }

    #[test]
    fn a_ringing_call_cannot_be_answered_here_while_the_phone_has_an_active_call() {
        let mut held = Held::default();
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert!(held.view(&mine(false), None).own.answer);
        let active = json!({"key": "a", "state": "active", "name": "A"});
        held.heard("one", "Pixel", DeviceCall::read(&active, 0).unwrap());
        let view = held.view(&mine(false), None);
        assert_eq!(view.call.as_ref().unwrap().name, "Alice");
        assert!(!view.own.answer);
        assert!(held.has_call("one"));
        assert!(!held.has_call("two"));
    }

    #[test]
    fn a_call_here_still_shows_when_the_phone_link_dropped_its_notification() {
        let held = Held::default();
        let taken = here("one", "a");
        let view = held.view(&mine(false), Some(&taken));
        assert!(view.own.here.is_some());
        assert_eq!(view.call.unwrap().name, "Alice");
        assert_eq!(view.account, "Pixel");
    }

    #[test]
    fn the_newest_active_call_of_a_device_is_its_active_key() {
        let mut held = Held::default();
        let active = |key: &str| json!({"key": key, "state": "active"});
        held.heard("one", "Pixel", DeviceCall::read(&active("a"), 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&active("b"), 0).unwrap());
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert_eq!(held.active_key("one").as_deref(), Some("b"));
        assert_eq!(held.active_key("two"), None);
    }

    #[test]
    fn a_device_knows_which_keys_it_holds() {
        let mut held = Held::default();
        held.heard("one", "Pixel", DeviceCall::read(&told(), 0).unwrap());
        assert!(held.has_key("one", "0|com.example.incall|1"));
        assert!(!held.has_key("one", "other"));
        assert!(!held.has_key("two", "0|com.example.incall|1"));
    }
}
