use serde_json::Value;

use super::super::bridge::{self, BridgeError};
use super::super::{Reader, Tag, look, now_s};
use super::calls::{self, Around};
use super::list_reads::ListReads;
use super::people::{self, Person, people_of};
use super::phone_data::PhoneAsked;
use super::state::{PhoneState, off_topic};

pub(in super::super) const CALLS: &str = "inbox.calls";
pub(in super::super) const PEOPLE: &str = "inbox.phone_people";
const PHONE: &str = "inbox.phone";
const PHONE_PROPERTY: &str = "Phone";
const SEARCHED: &str = "search";
const CALLS_LISTED: u32 = 200;

pub(in super::super) fn people_search_of(topic: &str, args: &[String]) -> Option<String> {
    let family = topic.split_once('/').map(|(family, _)| family)?;
    match args {
        [searched, query] if family == PEOPLE && searched == SEARCHED => Some(query.clone()),
        _ => None,
    }
}

impl Reader {
    fn phone_found(&self) -> Option<PhoneState> {
        self.daemons.values().find_map(|daemon| {
            let prop = daemon.service.props.get(PHONE_PROPERTY)?;
            PhoneState::of(&daemon.service.name, prop)
        })
    }

    pub(in super::super) fn phone_follows(&mut self) {
        let found = self.phone_found();
        let same_phone = match (&self.phone.state, &found) {
            (Some(old), Some(new)) => old.service == new.service && old.device == new.device,
            (None, None) => true,
            _ => false,
        };
        if !same_phone {
            self.phone.forget();
            self.publish_phone_lists();
        }
        self.phone.state = found;
        self.publish_phone_state();
        if self.phone.came_back() {
            self.ask_wanted_pictures();
        }
        self.ask_people();
        if self.window_shown {
            self.ask_calls();
        }
    }

    pub(in super::super) fn phone_window_shown(&mut self, shown: bool) {
        if !shown {
            self.phone.calls.clear();
            self.phone.calls_reads = ListReads::default();
            self.publish_phone_calls();
            return;
        }
        self.ask_people();
        self.ask_calls();
    }

    fn ask_people(&mut self) {
        let Some(stamp) = self.phone.people_stamp() else {
            return;
        };
        let serial = self.phone.next_serial();
        if self.phone.people_reads.start(serial, stamp) {
            self.ask_phone("PhoneBook", Vec::new(), PhoneAsked::People { serial });
        }
    }

    fn ask_calls(&mut self) {
        let Some(stamp) = self.phone.calls_stamp() else {
            return;
        };
        let serial = self.phone.next_serial();
        if self.phone.calls_reads.start(serial, stamp) {
            let args = vec![CALLS_LISTED.into()];
            self.ask_phone("RecentCalls", args, PhoneAsked::Calls { serial });
        }
    }

    fn ask_phone(&self, method: &'static str, args: Vec<Value>, asked: PhoneAsked) {
        if let Some(service) = self.phone.service() {
            self.ask(service, method, args, Tag::Phone(asked));
        }
    }

    fn ask_wanted_pictures(&mut self) {
        let Some(service) = self.phone.service().map(String::from) else {
            return;
        };
        let phone = &mut self.phone;
        let in_calls = phone.calls.iter().map(|call| {
            [
                look::text(call, "person"),
                look::text(call, "picture"),
                look::text(call, "picture_path"),
            ]
        });
        let book = &phone.people;
        let in_searches = phone
            .searches
            .values()
            .flat_map(|query| people::found(book, query))
            .map(|person| {
                [
                    person.id.as_str(),
                    person.picture.as_str(),
                    person.picture_path.as_str(),
                ]
            });
        let pictures = &mut phone.pictures;
        let wanted: Vec<String> = in_calls
            .chain(in_searches)
            .filter(|[id, hash, path]| pictures.ask_once(id, hash, path))
            .map(|[id, ..]| id.to_string())
            .collect();
        for id in wanted {
            self.ask(&service, "ContactPicture", vec![id.into()], Tag::Told);
        }
    }

    pub(in super::super) fn phone_answered(
        &mut self,
        asked: PhoneAsked,
        answer: Result<Value, BridgeError>,
    ) {
        match asked {
            PhoneAsked::People { serial } => self.got_people(serial, answer),
            PhoneAsked::Calls { serial } => self.got_calls(serial, answer),
        }
    }

    fn got_people(&mut self, serial: u64, answer: Result<Value, BridgeError>) {
        let Some(stamp) = self.phone.people_reads.ended(serial, answer.is_ok()) else {
            return;
        };
        if let Ok(rows) = answer {
            self.phone.people = people_of(&bridge::rows(rows));
            self.publish_people();
            self.publish_people_searches();
            self.ask_wanted_pictures();
        }
        if self.phone.people_stamp() != Some(stamp) {
            self.ask_people();
        }
    }

    fn got_calls(&mut self, serial: u64, answer: Result<Value, BridgeError>) {
        let Some(stamp) = self.phone.calls_reads.ended(serial, answer.is_ok()) else {
            return;
        };
        if let Ok(rows) = answer {
            self.phone.calls = bridge::rows(rows);
            self.publish_phone_calls();
            self.ask_wanted_pictures();
        }
        if self.phone.calls_stamp() != Some(stamp) {
            self.ask_calls();
        }
    }

    fn publish_phone_state(&mut self) {
        let topic = self
            .phone
            .state
            .as_ref()
            .map_or_else(off_topic, PhoneState::topic);
        if self.phone.topic != topic {
            self.ctx.state(PHONE, topic.clone());
            self.phone.topic = topic;
        }
    }

    fn publish_phone_lists(&self) {
        self.publish_people();
        self.publish_people_searches();
        self.publish_phone_calls();
    }

    pub(in super::super) fn publish_phone_calls(&self) {
        let rows = match &self.phone.state {
            Some(phone) => calls::rows(
                &self.phone.calls,
                &Around {
                    phone,
                    now: now_s(),
                    tz: &self.tz,
                },
            ),
            None => Vec::new(),
        };
        self.ctx.list(CALLS, rows);
    }

    fn publish_people(&self) {
        let rows = self.phone.people.iter().map(Person::row).collect();
        self.ctx.list(PEOPLE, rows);
    }

    fn publish_people_search(&self, topic: &str, query: &str) {
        let rows = people::found(&self.phone.people, query)
            .into_iter()
            .map(Person::row)
            .collect();
        self.ctx.list(topic, rows);
    }

    fn publish_people_searches(&self) {
        for (topic, query) in &self.phone.searches {
            self.publish_people_search(topic, query);
        }
    }

    pub(in super::super) fn open_people_search(&mut self, topic: &str, query: String) {
        self.publish_people_search(topic, &query);
        self.phone.searches.insert(topic.to_string(), query);
        self.ask_wanted_pictures();
    }

    pub(in super::super) fn close_people_search(&mut self, topic: &str) {
        self.phone.searches.remove(topic);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_people_search_topic_names_its_query() {
        let args = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(
            people_search_of("inbox.phone_people/search/ali", &args(&["search", "ali"])),
            Some("ali".into())
        );
        assert_eq!(
            people_search_of("inbox.phone_people/other/ali", &args(&["other", "ali"])),
            None
        );
        assert_eq!(
            people_search_of("inbox.chats/search/ali", &args(&["search", "ali"])),
            None
        );
    }
}
