use std::collections::BTreeMap;
use std::mem;

use serde_json::{Map, Value};

use super::list_reads::{ListReads, ListStamp};
use super::people::Person;
use super::pictures::Pictures;
use super::state::PhoneState;

#[derive(Clone, Copy, Debug)]
pub(in super::super) enum PhoneAsked {
    People { serial: u64 },
    Calls { serial: u64 },
}

#[derive(Debug, Default)]
pub(in super::super) struct PhoneData {
    pub state: Option<PhoneState>,
    pub people_reads: ListReads,
    pub calls_reads: ListReads,
    pub people: Vec<Person>,
    pub calls: Vec<Map<String, Value>>,
    pub searches: BTreeMap<String, String>,
    pub pictures: Pictures,
    pub topic: Value,
    last_serial: u64,
}

impl PhoneData {
    pub(in super::super) fn on(&self) -> bool {
        self.state.as_ref().is_some_and(PhoneState::on)
    }

    pub(in super::super) fn service(&self) -> Option<&str> {
        self.state.as_ref().map(|state| state.service.as_str())
    }

    pub(in super::super) fn people_stamp(&self) -> Option<ListStamp> {
        let stamps = self.state.as_ref()?.stamps;
        Some(ListStamp {
            list: stamps.people,
            pictures: stamps.pictures,
        })
    }

    pub(in super::super) fn calls_stamp(&self) -> Option<ListStamp> {
        let stamps = self.state.as_ref()?.stamps;
        Some(ListStamp {
            list: stamps.calls,
            pictures: stamps.pictures,
        })
    }

    pub(in super::super) fn next_serial(&mut self) -> u64 {
        self.last_serial += 1;
        self.last_serial
    }

    pub(in super::super) fn came_back(&mut self) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| self.pictures.phone_is(state.linked, state.stamps.pictures))
    }

    pub(in super::super) fn forget(&mut self) {
        let searches = mem::take(&mut self.searches);
        *self = PhoneData {
            searches,
            last_serial: self.last_serial,
            ..PhoneData::default()
        };
    }
}
