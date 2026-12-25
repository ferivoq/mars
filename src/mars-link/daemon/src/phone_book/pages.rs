use serde::Deserialize;
use serde::Deserializer;
use serde_json::Value;

use super::book::CallEntry;
use super::book::CallKind;
use super::book::Need;
use super::book::Number;
use super::book::Person;
use crate::hash::is_hash;
use crate::text::clipped;

const MOST_ID_CHARS: usize = 64;
const MOST_NAME_CHARS: usize = 200;
const MOST_NUMBER_CHARS: usize = 80;
const MOST_LABEL_CHARS: usize = 60;
const NEEDS_CONTACTS: &str = "contacts";
const NEEDS_CALL_LOG: &str = "call_log";

#[derive(Deserialize)]
#[serde(untagged)]
enum IdTold {
    Text(String),
    Number(u64),
}

fn id_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(match IdTold::deserialize(deserializer)? {
        IdTold::Text(text) => text,
        IdTold::Number(number) => number.to_string(),
    })
}

fn ids_text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    struct Wrapped(#[serde(deserialize_with = "id_text")] String);
    let wrapped = Vec::<Wrapped>::deserialize(deserializer)?;
    Ok(wrapped.into_iter().map(|Wrapped(id)| id).collect())
}

#[derive(Deserialize)]
struct PersonTold {
    #[serde(deserialize_with = "id_text")]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    numbers: Vec<Number>,
    #[serde(default)]
    starred: bool,
    #[serde(default)]
    picture: Option<String>,
}

#[derive(Deserialize)]
struct PeopleTold {
    #[serde(default)]
    full: bool,
    #[serde(default)]
    upto: u64,
    #[serde(default)]
    people: Vec<PersonTold>,
    #[serde(default, deserialize_with = "ids_text")]
    gone: Vec<String>,
    #[serde(default)]
    more: bool,
    #[serde(default)]
    needs: Option<String>,
}

#[derive(Deserialize)]
struct CallTold {
    #[serde(deserialize_with = "id_text")]
    id: String,
    #[serde(default)]
    number: String,
    #[serde(default)]
    name: Option<String>,
    kind: String,
    #[serde(default)]
    when: u64,
    #[serde(default)]
    seconds: u64,
    #[serde(default)]
    sim: Option<String>,
}

#[derive(Deserialize)]
struct CallsTold {
    #[serde(default)]
    full: bool,
    #[serde(default)]
    calls: Vec<CallTold>,
    #[serde(default)]
    more: bool,
    #[serde(default)]
    needs: Option<String>,
}

pub(crate) struct PeoplePage {
    pub(crate) full: bool,
    pub(crate) upto_ms: u64,
    pub(crate) people: Vec<Person>,
    pub(crate) gone: Vec<String>,
    pub(crate) more: bool,
    pub(crate) needs: Option<Need>,
}

pub(crate) struct CallsPage {
    pub(crate) full: bool,
    pub(crate) calls: Vec<CallEntry>,
    pub(crate) more: bool,
    pub(crate) needs: Option<Need>,
}

pub(crate) struct PictureTold {
    pub(crate) hash: String,
    pub(crate) jpeg: Option<String>,
}

impl PeoplePage {
    pub(crate) fn read(body: Value) -> Option<Self> {
        let told: PeopleTold = serde_json::from_value(body).ok()?;
        Some(Self {
            full: told.full,
            upto_ms: told.upto,
            people: told.people.into_iter().filter_map(person).collect(),
            gone: told.gone,
            more: told.more,
            needs: told.needs.and_then(|need| read_need(&need)),
        })
    }
}

impl CallsPage {
    pub(crate) fn read(body: Value) -> Option<Self> {
        let told: CallsTold = serde_json::from_value(body).ok()?;
        Some(Self {
            full: told.full,
            calls: told.calls.into_iter().filter_map(call).collect(),
            more: told.more,
            needs: told.needs.and_then(|need| read_need(&need)),
        })
    }
}

impl PictureTold {
    pub(crate) fn read(body: &Value) -> Option<Self> {
        let text = |field: &str| body.get(field).and_then(Value::as_str);
        Some(Self {
            hash: text("picture").filter(|hash| is_hash(hash))?.to_owned(),
            jpeg: text("jpeg").map(str::to_owned),
        })
    }
}

pub(crate) fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= MOST_ID_CHARS && !id.chars().any(char::is_control)
}

fn read_need(need: &str) -> Option<Need> {
    match need {
        NEEDS_CONTACTS => Some(Need::Contacts),
        NEEDS_CALL_LOG => Some(Need::CallLog),
        _ => None,
    }
}

fn person(told: PersonTold) -> Option<Person> {
    if !is_id(&told.id) {
        return None;
    }
    let numbers: Vec<Number> = told
        .numbers
        .into_iter()
        .filter(|number| !number.number.trim().is_empty())
        .map(|number| Number {
            number: clipped(&number.number, MOST_NUMBER_CHARS),
            label: clipped(&number.label, MOST_LABEL_CHARS),
        })
        .collect();
    if numbers.is_empty() {
        return None;
    }
    Some(Person {
        id: told.id,
        name: clipped(&told.name, MOST_NAME_CHARS),
        numbers,
        starred: told.starred,
        picture: told.picture.filter(|hash| is_hash(hash)),
    })
}

fn call(told: CallTold) -> Option<CallEntry> {
    if !is_id(&told.id) {
        return None;
    }
    let kind = match told.kind.as_str() {
        "in" => CallKind::In,
        "out" => CallKind::Out,
        "missed" => CallKind::Missed,
        "rejected" => CallKind::Rejected,
        "blocked" => CallKind::Blocked,
        "voicemail" => CallKind::Voicemail,
        _ => return None,
    };
    Some(CallEntry {
        id: told.id,
        number: clipped(&told.number, MOST_NUMBER_CHARS),
        name: told
            .name
            .filter(|name| !name.trim().is_empty())
            .map(|name| clipped(&name, MOST_NAME_CHARS)),
        kind,
        when_ms: told.when,
        seconds: told.seconds,
        sim: told.sim.filter(|sim| is_id(sim)),
    })
}
