use serde_json::json;

use super::ONE_OF_MANY;
use super::sources::Account;
use super::sources::Chat;
use super::sources::Link;
use super::sources::PhoneNumber;
use super::sources::PhonePerson;
use super::sources::Sources;
use crate::modules::launcher::act::Act;
use crate::modules::launcher::dial;
use crate::modules::launcher::things::{CALL_VERB, MESSAGE_VERB, Thing};
use crate::util::phone_number::{self, GLYPH_CALL};

const GLYPH_CHAT: &str = "\u{F0361}";
const CALL_WEIGHT: f64 = 0.8;
const KIND: &str = "Inbox";
const WINDOW: &str = "messages";
const ACCOUNTS_PAGE: &str = "accounts";
const MISSING_WEIGHT: f64 = 0.85;

pub(super) fn things(sources: &dyn Sources) -> Vec<Thing> {
    let mut found: Vec<Thing> = sources.accounts().into_iter().map(account_thing).collect();
    for (service, chats) in sources.chats() {
        found.extend(chats.iter().map(|chat| chat_thing(&service, chat)));
        found.extend(
            chats
                .iter()
                .filter(|chat| chat.calls)
                .map(|chat| call_thing(&service, chat)),
        );
    }
    if sources.phone().is_some() {
        for person in sources.phone_people() {
            found.extend(
                person
                    .numbers
                    .iter()
                    .map(|number| number_thing(&person, number)),
            );
        }
    }
    found
}

fn account_thing(account: Account) -> Thing {
    let Account {
        service,
        name,
        glyph,
        link,
    } = account;
    let thing = Thing::new(name.clone(), KIND, &service)
        .glyph(&glyph)
        .key(format!("account:{service}"));
    match link {
        Link::Connected { unread } => thing
            .sub(unread_words(unread))
            .act(Act::open_panel(WINDOW, &[&service])),
        Link::Waiting { status } => thing
            .sub(status)
            .act(Act::open_panel(WINDOW, &[ACCOUNTS_PAGE])),
        Link::Missing => thing
            .shown_as(format!("Connect {name}"))
            .weight(MISSING_WEIGHT)
            .act(Act::open_panel(WINDOW, &[ACCOUNTS_PAGE])),
    }
}

fn chat_thing(service: &str, chat: &Chat) -> Thing {
    Thing::new(
        format!("Message {}", chat.name),
        service,
        &format!("message chat text write reply {service} {}", chat.name),
    )
    .glyph(GLYPH_CHAT)
    .verbs(&[MESSAGE_VERB])
    .needs_name()
    .sub(unread_words(chat.unread))
    .weight(ONE_OF_MANY)
    .key(format!("chat:{service}:{}", chat.id))
    .act(Act::open_panel("inbox", &[service, chat.id.as_str()]))
}

fn call_thing(service: &str, chat: &Chat) -> Thing {
    Thing::new(
        format!("Call {}", chat.name),
        service,
        &format!("{service} {}", chat.name),
    )
    .glyph(GLYPH_CALL)
    .verbs(&[CALL_VERB])
    .needs_name()
    .weight(CALL_WEIGHT)
    .key(format!("call:{service}:{}", chat.id))
    .act(Act::command(
        "inbox.call_start",
        json!({"service": service, "chat": chat.id}),
    ))
}

fn number_thing(person: &PhonePerson, number: &PhoneNumber) -> Thing {
    let digits = phone_number::digits(&number.number);
    let sub = if number.label.is_empty() {
        number.number.clone()
    } else {
        format!("{} · {}", number.label, number.number)
    };
    Thing::new(
        format!("Call {}", person.name),
        dial::KIND,
        &format!("{} {digits}", person.name),
    )
    .glyph(GLYPH_CALL)
    .sub(sub)
    .verbs(&[CALL_VERB])
    .needs_name()
    .weight(CALL_WEIGHT)
    .key(format!("phone:{}:{}", person.id, number.number))
    .act(Act::command(
        "inbox.call_number",
        json!({"number": number.number}),
    ))
}

fn unread_words(unread: i64) -> String {
    if unread == 0 {
        String::new()
    } else {
        format!("{unread} unread")
    }
}

#[cfg(test)]
mod tests;
