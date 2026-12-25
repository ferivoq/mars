use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::HashSet;

use serde::Deserialize;
use serde::Serialize;

use super::pages::CallsPage;
use super::pages::PeoplePage;

pub(crate) const MOST_CALLS: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Number {
    pub(crate) number: String,
    #[serde(default)]
    pub(crate) label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Person {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) numbers: Vec<Number>,
    #[serde(default)]
    pub(crate) starred: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) picture: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CallKind {
    In,
    Out,
    Missed,
    Rejected,
    Blocked,
    Voicemail,
}

impl CallKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Missed => "missed",
            Self::Rejected => "rejected",
            Self::Blocked => "blocked",
            Self::Voicemail => "voicemail",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CallEntry {
    pub(crate) id: String,
    pub(crate) number: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    pub(crate) kind: CallKind,
    pub(crate) when_ms: u64,
    pub(crate) seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sim: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Need {
    Contacts,
    CallLog,
}

impl Need {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Contacts => "contacts",
            Self::CallLog => "call_log",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Moved {
    pub(crate) people: bool,
    pub(crate) calls: bool,
    pub(crate) phone: bool,
}

impl Moved {
    pub(crate) fn any(self) -> bool {
        self.people || self.calls || self.phone
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct DeviceBook {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) linked_at_ms: u64,
    #[serde(default)]
    pub(crate) people: BTreeMap<String, Person>,
    #[serde(default)]
    pub(crate) people_upto_ms: u64,
    #[serde(skip)]
    pending_upto_ms: Option<u64>,
    #[serde(skip)]
    staged_people: Option<BTreeMap<String, Person>>,
    #[serde(default)]
    pub(crate) calls: Vec<CallEntry>,
    #[serde(skip)]
    staged_calls: Option<Vec<CallEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seen_at_ms: Option<u64>,
    #[serde(default)]
    pub(crate) needs: BTreeSet<Need>,
}

impl DeviceBook {
    pub(crate) fn link_started(&mut self, now_ms: u64) {
        self.linked_at_ms = now_ms;
        self.pending_upto_ms = None;
        self.staged_people = None;
        self.staged_calls = None;
    }

    pub(crate) fn people_told(&mut self, page: PeoplePage) -> Moved {
        if let Some(need) = page.needs {
            return Moved {
                phone: self.needs.insert(need),
                ..Moved::default()
            };
        }
        let mut moved = Moved {
            phone: self.needs.remove(&Need::Contacts),
            ..Moved::default()
        };
        if page.full {
            self.staged_people = Some(BTreeMap::new());
            self.pending_upto_ms = None;
        }
        let pending = self.pending_upto_ms.unwrap_or_default().max(page.upto_ms);
        if let Some(staged) = self.staged_people.as_mut() {
            merge_people(staged, page.people, &page.gone);
        } else {
            moved.people = merge_people(&mut self.people, page.people, &page.gone);
        }
        if page.more {
            self.pending_upto_ms = Some(pending);
            return moved;
        }
        self.pending_upto_ms = None;
        self.people_upto_ms = self.people_upto_ms.max(pending);
        if let Some(staged) = self.staged_people.take() {
            moved.people = staged != self.people;
            self.people = staged;
        }
        moved
    }

    pub(crate) fn calls_told(&mut self, page: CallsPage) -> Moved {
        if let Some(need) = page.needs {
            return Moved {
                phone: self.needs.insert(need),
                ..Moved::default()
            };
        }
        let mut moved = Moved {
            phone: self.needs.remove(&Need::CallLog),
            ..Moved::default()
        };
        if page.full {
            self.staged_calls = Some(Vec::new());
        }
        if let Some(staged) = self.staged_calls.as_mut() {
            merge_calls(staged, page.calls);
        } else {
            moved.calls = merge_calls(&mut self.calls, page.calls);
        }
        if !page.more {
            if let Some(staged) = self.staged_calls.take() {
                moved.calls = staged != self.calls;
                self.calls = staged;
            }
            if self.seen_at_ms.is_none() {
                self.seen_at_ms = Some(self.newest_call_ms());
                moved.phone = true;
            }
        }
        moved.phone |= moved.calls;
        moved
    }

    pub(crate) fn seen(&mut self, now_ms: u64) -> bool {
        let moved = self.missed() > 0;
        self.seen_at_ms = Some(now_ms.max(self.newest_call_ms()));
        moved
    }

    pub(crate) fn missed(&self) -> u32 {
        let Some(seen_at) = self.seen_at_ms else {
            return 0;
        };
        let count = self
            .calls
            .iter()
            .filter(|call| call.kind == CallKind::Missed && call.when_ms > seen_at)
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    pub(crate) fn newest_call_ms(&self) -> u64 {
        self.calls.first().map_or(0, |call| call.when_ms)
    }

    pub(crate) fn pictures_in_use(&self) -> HashSet<String> {
        self.people
            .values()
            .filter_map(|person| person.picture.clone())
            .collect()
    }
}

fn merge_people(people: &mut BTreeMap<String, Person>, told: Vec<Person>, gone: &[String]) -> bool {
    let mut moved = false;
    for id in gone {
        moved |= people.remove(id).is_some();
    }
    for person in told {
        if people.get(&person.id) != Some(&person) {
            people.insert(person.id.clone(), person);
            moved = true;
        }
    }
    moved
}

fn merge_calls(calls: &mut Vec<CallEntry>, told: Vec<CallEntry>) -> bool {
    let ids: HashSet<&str> = told.iter().map(|call| call.id.as_str()).collect();
    let before = calls.len();
    calls.retain(|call| !ids.contains(call.id.as_str()));
    let moved = before != calls.len() || !told.is_empty();
    calls.extend(told);
    calls.sort_by(|a, b| b.when_ms.cmp(&a.when_ms).then_with(|| a.id.cmp(&b.id)));
    calls.truncate(MOST_CALLS);
    moved
}
