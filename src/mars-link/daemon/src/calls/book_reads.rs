use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use tokio::sync::watch;
use zbus::Connection;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value as Variant;

use super::Actor;
use super::place::Dialer;
use super::server::OBJECT_PATH;
use super::server::Phone;
use super::sims::Sim;
use crate::phone_book::BookState;
use crate::phone_book::Number;
use crate::phone_book::Person;
use crate::phone_book::RecentCall;

pub(super) type Dict = HashMap<String, OwnedValue>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PhoneSims {
    pub(super) sims: Vec<Sim>,
    pub(super) default: Option<String>,
    pub(super) needs: Option<String>,
}

impl PhoneSims {
    fn default_sim(&self) -> String {
        self.default
            .clone()
            .or_else(|| self.sims.first().map(|sim| sim.id.clone()))
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Picked {
    pub(super) phones: HashMap<String, PhoneSims>,
}

impl Picked {
    pub(super) fn of(dialer: &Dialer) -> Option<Self> {
        let phones: HashMap<String, PhoneSims> = dialer
            .sims_by_device()
            .iter()
            .map(|(device, sims)| {
                let told = PhoneSims {
                    sims: sims.listed.clone(),
                    default: sims.default.clone(),
                    needs: sims.needs().map(str::to_owned),
                };
                (device.clone(), told)
            })
            .collect();
        (!phones.is_empty()).then_some(Self { phones })
    }

    pub(super) fn sims_of(picked: Option<&Self>, device: &str) -> PhoneSims {
        picked
            .and_then(|picked| picked.phones.get(device))
            .cloned()
            .unwrap_or_default()
    }
}

fn owned(fields: Vec<(&str, Variant<'static>)>) -> Dict {
    fields
        .into_iter()
        .filter_map(|(key, value)| Some((key.to_owned(), value.try_into_owned().ok()?)))
        .collect()
}

fn pairs(fields: Vec<(&str, Variant<'static>)>) -> HashMap<String, Variant<'static>> {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn sim_row(sim: &Sim) -> HashMap<String, Variant<'static>> {
    pairs(vec![
        ("id", sim.id.clone().into()),
        ("label", sim.label.clone().into()),
    ])
}

fn number_row(number: &Number) -> HashMap<String, Variant<'static>> {
    pairs(vec![
        ("number", number.number.clone().into()),
        ("label", number.label.clone().into()),
    ])
}

pub(super) fn phone_dict(device: &str, sims: &PhoneSims, state: &BookState) -> Dict {
    let listed: Vec<HashMap<String, Variant<'static>>> = if state.linked {
        sims.sims.iter().map(sim_row).collect()
    } else {
        Vec::new()
    };
    let mut needs: Vec<String> = state
        .needs
        .iter()
        .map(|need| need.as_str().to_owned())
        .collect();
    if let Some(need) = sims.needs.as_ref().filter(|_| state.linked)
        && !needs.contains(need)
    {
        needs.push(need.clone());
    }
    let default_sim = if state.linked {
        sims.default_sim()
    } else {
        String::new()
    };
    owned(vec![
        ("device", device.to_owned().into()),
        ("name", state.name.clone().into()),
        ("linked", state.linked.into()),
        ("sims", listed.into()),
        ("default_sim", default_sim.into()),
        ("missed", state.missed.into()),
        ("needs", needs.into()),
        ("calls", state.stamps.calls.into()),
        ("people", state.stamps.people.into()),
        ("pictures", state.stamps.pictures.into()),
    ])
}

pub(super) fn call_row(call: RecentCall, sims: &[Sim], picture_path: Option<&Path>) -> Dict {
    let when_ms = call
        .when
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or_default();
    let mut fields: Vec<(&str, Variant<'static>)> = vec![
        ("id", call.id.into()),
        ("number", call.number.into()),
        ("kind", call.kind.as_str().into()),
        ("when", when_ms.into()),
        ("seconds", call.length.as_secs().into()),
    ];
    if let Some(name) = call.name {
        fields.push(("name", name.into()));
    }
    if let Some(person) = call.person {
        fields.push(("person", person.into()));
    }
    push_picture(&mut fields, call.picture, picture_path);
    if let Some(id) = call.sim {
        if let Some(sim) = sims.iter().find(|sim| sim.id == id) {
            fields.push(("sim", sim.label.clone().into()));
        }
        fields.push(("sim_id", id.into()));
    }
    owned(fields)
}

pub(super) fn person_row(person: Person, picture_path: Option<&Path>) -> Dict {
    let numbers: Vec<HashMap<String, Variant<'static>>> =
        person.numbers.iter().map(number_row).collect();
    let mut fields: Vec<(&str, Variant<'static>)> = vec![
        ("id", person.id.into()),
        ("name", person.name.into()),
        ("numbers", numbers.into()),
        ("starred", person.starred.into()),
    ];
    push_picture(&mut fields, person.picture, picture_path);
    owned(fields)
}

fn push_picture(
    fields: &mut Vec<(&str, Variant<'static>)>,
    hash: Option<String>,
    path: Option<&Path>,
) {
    let Some(hash) = hash else {
        return;
    };
    fields.push(("picture", hash.into()));
    if let Some(path) = path {
        fields.push(("picture_path", path.to_string_lossy().into_owned().into()));
    }
}

impl Actor {
    pub(super) fn pick_phone(&self) {
        let now = Picked::of(&self.dialer);
        self.picked.send_if_modified(|picked| {
            if *picked == now {
                return false;
            }
            *picked = now;
            true
        });
    }
}

pub(super) async fn follow(
    bus: Connection,
    mut book: watch::Receiver<u64>,
    mut picked: watch::Receiver<Option<Picked>>,
) {
    loop {
        let moved = tokio::select! {
            moved = book.changed() => moved,
            moved = picked.changed() => moved,
        };
        if moved.is_err() {
            return;
        }
        signal(&bus).await;
    }
}

async fn signal(bus: &Connection) {
    let Ok(iface) = bus.object_server().interface::<_, Phone>(OBJECT_PATH).await else {
        return;
    };
    let phone = iface.get().await;
    if let Err(error) = phone.phone_changed(iface.signal_emitter()).await {
        log::debug!("a phone change was not signalled: {error}");
    }
    phone.want_picture();
    if phone.shows_call()
        && let Err(error) = phone.call_changed(iface.signal_emitter()).await
    {
        log::debug!("a caller's picture was not signalled: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::phone_book::CallKind;
    use crate::phone_book::Need;
    use crate::phone_book::Stamps;

    fn sim(id: &str, label: &str) -> Sim {
        Sim {
            id: id.to_owned(),
            label: label.to_owned(),
        }
    }

    fn phone_sims(default: Option<&str>) -> PhoneSims {
        PhoneSims {
            sims: vec![sim("s1", "Work"), sim("s2", "Home")],
            default: default.map(str::to_owned),
            needs: None,
        }
    }

    fn state(linked: bool) -> BookState {
        BookState {
            name: "Alice's phone".to_owned(),
            linked,
            missed: 3,
            needs: vec![Need::CallLog],
            stamps: Stamps {
                calls: 7,
                people: 8,
                pictures: 9,
            },
        }
    }

    fn word(dict: &Dict, key: &str) -> String {
        dict.get(key)
            .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
            .unwrap_or_default()
    }

    fn count(dict: &Dict, key: &str) -> u64 {
        dict.get(key)
            .and_then(|value| u64::try_from(value.try_clone().ok()?).ok())
            .unwrap_or_default()
    }

    fn flag(dict: &Dict, key: &str) -> bool {
        dict.get(key)
            .and_then(|value| bool::try_from(value.try_clone().ok()?).ok())
            .unwrap_or_default()
    }

    fn needs(dict: &Dict) -> Vec<String> {
        dict.get("needs")
            .and_then(|value| Vec::<String>::try_from(value.try_clone().ok()?).ok())
            .unwrap_or_default()
    }

    fn rows(dict: &Dict, key: &str) -> Vec<Dict> {
        dict.get(key)
            .and_then(|value| Vec::<Dict>::try_from(value.try_clone().ok()?).ok())
            .unwrap_or_default()
    }

    #[test]
    fn the_phone_names_its_default_sim_else_the_first() {
        let linked = state(true);
        let dict = phone_dict("d1", &phone_sims(Some("s2")), &linked);
        assert_eq!(word(&dict, "default_sim"), "s2");
        assert!(!dict.contains_key("sim"));
        let dict = phone_dict("d1", &phone_sims(None), &linked);
        assert_eq!(word(&dict, "default_sim"), "s1");
    }

    #[test]
    fn the_phone_carries_the_book_state() {
        let dict = phone_dict("d1", &phone_sims(None), &state(true));
        assert_eq!(word(&dict, "device"), "d1");
        assert_eq!(word(&dict, "name"), "Alice's phone");
        assert!(flag(&dict, "linked"));
        let missed = dict
            .get("missed")
            .and_then(|value| u32::try_from(value.try_clone().ok()?).ok());
        assert_eq!(missed, Some(3));
        assert_eq!(count(&dict, "calls"), 7);
        assert_eq!(count(&dict, "people"), 8);
        assert_eq!(count(&dict, "pictures"), 9);
        assert_eq!(needs(&dict), vec!["call_log".to_owned()]);
        let sims = rows(&dict, "sims");
        assert_eq!(sims.len(), 2);
        assert_eq!(word(&sims[1], "label"), "Home");
    }

    #[test]
    fn an_unlinked_phone_keeps_its_book_and_shows_no_sims() {
        let dict = phone_dict("d1", &phone_sims(Some("s2")), &state(false));
        assert!(!flag(&dict, "linked"));
        assert_eq!(word(&dict, "name"), "Alice's phone");
        assert_eq!(count(&dict, "calls"), 7);
        assert!(rows(&dict, "sims").is_empty());
        assert_eq!(word(&dict, "default_sim"), "");
    }

    #[test]
    fn the_phone_needs_what_its_sims_said() {
        let told = PhoneSims {
            needs: Some("phone_calls".to_owned()),
            ..PhoneSims::default()
        };
        let dict = phone_dict("d1", &told, &state(true));
        assert_eq!(
            needs(&dict),
            vec!["call_log".to_owned(), "phone_calls".to_owned()]
        );
        assert_eq!(word(&dict, "default_sim"), "");
    }

    #[test]
    fn a_device_without_sims_told_has_none() {
        let picked = Picked {
            phones: HashMap::from([("d1".to_owned(), phone_sims(None))]),
        };
        assert_eq!(Picked::sims_of(Some(&picked), "d1").sims.len(), 2);
        assert_eq!(Picked::sims_of(Some(&picked), "d2"), PhoneSims::default());
        assert_eq!(Picked::sims_of(None, "d1"), PhoneSims::default());
    }

    #[test]
    fn a_call_row_keeps_the_sim_id_and_the_time_in_ms() {
        let row = call_row(
            RecentCall {
                id: "1".to_owned(),
                number: "5550100".to_owned(),
                name: Some("Bob".to_owned()),
                person: Some("p2".to_owned()),
                picture: Some("00112233aabbccdd".to_owned()),
                kind: CallKind::Missed,
                when: UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
                length: Duration::from_secs(42),
                sim: Some("s2".to_owned()),
            },
            &phone_sims(None).sims,
            None,
        );
        assert_eq!(word(&row, "kind"), "missed");
        assert_eq!(word(&row, "name"), "Bob");
        assert_eq!(word(&row, "person"), "p2");
        assert_eq!(word(&row, "picture"), "00112233aabbccdd");
        assert!(!row.contains_key("picture_path"));
        assert_eq!(word(&row, "sim_id"), "s2");
        assert_eq!(word(&row, "sim"), "Home");
        assert_eq!(
            row.get("when")
                .and_then(|v| i64::try_from(v.try_clone().ok()?).ok()),
            Some(1_700_000_000_123)
        );
        assert_eq!(count(&row, "seconds"), 42);
    }

    #[test]
    fn a_call_row_leaves_out_what_it_lacks() {
        let row = call_row(
            RecentCall {
                id: "2".to_owned(),
                number: String::new(),
                name: None,
                person: None,
                picture: None,
                kind: CallKind::In,
                when: UNIX_EPOCH,
                length: Duration::ZERO,
                sim: None,
            },
            &[],
            None,
        );
        assert!(!row.contains_key("name"));
        assert!(!row.contains_key("person"));
        assert!(!row.contains_key("sim"));
        assert!(!row.contains_key("sim_id"));
    }

    #[test]
    fn a_call_on_a_sim_the_phone_no_longer_has_keeps_only_its_id() {
        let row = call_row(
            RecentCall {
                id: "3".to_owned(),
                number: "5550142".to_owned(),
                name: None,
                person: None,
                picture: None,
                kind: CallKind::Out,
                when: UNIX_EPOCH,
                length: Duration::ZERO,
                sim: Some("gone".to_owned()),
            },
            &phone_sims(None).sims,
            None,
        );
        assert_eq!(word(&row, "sim_id"), "gone");
        assert!(!row.contains_key("sim"));
    }

    #[test]
    fn a_person_row_has_numbers_and_the_picture_hash() {
        let path = Path::new("/state/phone-pictures/d1/00112233aabbccdd.jpg");
        let person = Person {
            id: "p1".to_owned(),
            name: "Charlie".to_owned(),
            numbers: vec![Number {
                number: "5550199".to_owned(),
                label: "Mobile".to_owned(),
            }],
            starred: true,
            picture: Some("00112233aabbccdd".to_owned()),
        };
        let row = person_row(person, Some(path));
        assert_eq!(word(&row, "picture"), "00112233aabbccdd");
        assert_eq!(
            word(&row, "picture_path"),
            "/state/phone-pictures/d1/00112233aabbccdd.jpg"
        );
        assert!(flag(&row, "starred"));
        let numbers = rows(&row, "numbers");
        assert_eq!(word(&numbers[0], "number"), "5550199");
        assert_eq!(word(&numbers[0], "label"), "Mobile");
    }
}
