use serde_json::Value;
use serde_json::json;

use super::things;
use crate::modules::launcher::live::Topics;
use crate::modules::launcher::row::Row;
use crate::modules::launcher::text::WORD;
use crate::modules::launcher::things::matches;
use crate::modules::launcher::things::parse;

fn inbox() -> Topics {
    let account = |name: &str, title: &str, word: &str| json!({"name": name, "title": title, "glyph": name, "word": word});
    let addable = |unit: &str, name: &str, another: bool| json!({"unit": unit, "name": name, "glyph": name, "another": another});
    let line = |view: &str, name: &str, unread: &str| json!({"view": view, "name": name, "unread": unread});
    let chat = |service: &str, id: &str, name: &str| json!({"service": service, "chat": id, "name": name, "unread": 1});
    let published = [
        (
            "inbox.accounts",
            json!({
                "installed": true,
                "accounts": [
                    account("WhatsApp", "WhatsApp", "Connected"),
                    account("WhatsApp2", "WhatsApp", "Connected"),
                    account("Slack", "Acme", "Connected"),
                    account("Gmail", "Gmail", "Needs signing in"),
                ],
                "addable": [
                    addable("whatsapp3", "WhatsApp", true),
                    addable("telegram", "Telegram", false),
                    addable("gmail2", "Gmail", true),
                    addable("slack2", "Slack", true),
                ],
            }),
        ),
        (
            "inbox.overview",
            json!({"views": [
                line("you", "For you", "4"),
                line("all", "All", ""),
                Value::Null,
                line("WhatsApp", "WhatsApp · +1 555 0100", "3"),
                line("WhatsApp2", "WhatsApp · +1 555 0199", ""),
                line("Slack", "Acme", "1"),
            ]}),
        ),
        (
            "inbox.recent",
            json!([chat("WhatsApp", "1@s", "Alice"), chat("Slack", "C1", "Bob")]),
        ),
    ];
    Topics(
        published
            .into_iter()
            .map(|(topic, value)| (topic.to_string(), value))
            .collect(),
    )
}

fn calling() -> Topics {
    let mut topics = inbox();
    let chat = |id: &str, name: &str, calls: bool| json!({"service": "WhatsApp", "chat": id, "name": name, "unread": 0, "calls": calls});
    topics.0.insert(
        "inbox.recent".into(),
        json!([
            chat("1@s", "Alice", true),
            chat("2@g", "Charlie Trek", false)
        ]),
    );
    topics.0.insert(
        "inbox.phone".into(),
        json!({"on": true, "device": "d1", "device_name": "Pixel", "linked": true}),
    );
    topics.0.insert(
        "inbox.phone_people".into(),
        json!([{"id": "7", "name": "Bob", "starred": false, "numbers": [
            {"number": "+15550100", "label": "Mobile"},
            {"number": "+15550199", "label": "Work"},
        ]}]),
    );
    topics
}

fn act_of(row: &Row) -> Value {
    row.act.as_ref().unwrap().wire()["steps"][0].clone()
}

fn found(topics: &Topics, typed: &str) -> Vec<Row> {
    let words: Vec<String> = typed.split(' ').map(String::from).collect();
    let mut rows = matches(&things(topics), &parse(&words));
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    rows
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_str()).collect()
}

fn opens(row: &Row) -> Value {
    row.act.as_ref().unwrap().wire()["steps"][0]["args"].clone()
}

#[test]
fn an_app_name_lists_its_accounts_above_its_chats() {
    let rows = found(&inbox(), "whatsapp");
    assert_eq!(
        titles(&rows),
        [
            "WhatsApp · +1 555 0100",
            "WhatsApp · +1 555 0199",
            "Message Alice"
        ]
    );
    assert_eq!(rows[0].sub, "3 unread");
    assert_eq!(rows[1].sub, "");
    assert_eq!(
        opens(&rows[1]),
        json!({"panel": "messages", "args": ["WhatsApp2"]})
    );
}

#[test]
fn an_account_with_a_name_of_its_own_answers_to_its_app_too() {
    assert_eq!(titles(&found(&inbox(), "acme")), ["Acme"]);
    assert_eq!(titles(&found(&inbox(), "slack")), ["Acme", "Message Bob"]);
}

#[test]
fn naming_a_person_gives_their_chat_alone() {
    assert_eq!(
        titles(&found(&inbox(), "whatsapp alice")),
        ["Message Alice"]
    );
}

#[test]
fn an_account_that_is_not_connected_says_why_and_opens_the_accounts_page() {
    let rows = found(&inbox(), "gmail");
    assert_eq!(titles(&rows), ["Gmail"]);
    assert_eq!(rows[0].sub, "Needs signing in");
    assert_eq!(
        opens(&rows[0]),
        json!({"panel": "messages", "args": ["accounts"]})
    );
}

#[test]
fn an_app_without_an_account_is_offered_only_by_its_name() {
    let rows = found(&inbox(), "telegram");
    assert_eq!(titles(&rows), ["Connect Telegram"]);
    assert_eq!(
        opens(&rows[0]),
        json!({"panel": "messages", "args": ["accounts"]})
    );
    assert_eq!(
        titles(&found(&inbox(), "connect telegram")),
        ["Connect Telegram"]
    );
    assert!(found(&inbox(), "connect").is_empty());
}

#[test]
fn without_the_inbox_there_are_no_accounts() {
    assert!(things(&Topics::default()).is_empty());
}

#[test]
fn asking_to_call_a_person_puts_their_call_first() {
    let rows = found(&calling(), "call alice");
    assert_eq!(titles(&rows), ["Call Alice"]);
    assert_eq!(
        act_of(&rows[0]),
        json!({"do": "inbox.call_start", "args": {"service": "WhatsApp", "chat": "1@s"}})
    );
    assert_eq!(titles(&found(&calling(), "ring alice")), ["Call Alice"]);
}

#[test]
fn a_bare_name_offers_the_message_first_and_the_call_below_apps() {
    let rows = found(&calling(), "alice");
    assert_eq!(titles(&rows), ["Message Alice", "Call Alice"]);
    assert!(rows[1].score < WORD);
}

#[test]
fn a_group_gets_no_call_row() {
    assert_eq!(
        titles(&found(&calling(), "charlie")),
        ["Message Charlie Trek"]
    );
    assert!(found(&calling(), "call charlie").is_empty());
}

#[test]
fn messaging_a_person_leaves_out_their_call() {
    assert_eq!(
        titles(&found(&calling(), "message alice")),
        ["Message Alice"]
    );
}

#[test]
fn a_phone_book_person_gets_a_call_row_per_number() {
    let rows = found(&calling(), "call bob");
    assert_eq!(titles(&rows), ["Call Bob", "Call Bob"]);
    let subs: Vec<&str> = rows.iter().map(|row| row.sub.as_str()).collect();
    assert_eq!(subs, ["Mobile · +15550100", "Work · +15550199"]);
    assert_eq!(
        act_of(&rows[0]),
        json!({"do": "inbox.call_number", "args": {"number": "+15550100"}})
    );
    assert_eq!(titles(&found(&calling(), "call 15550199")), ["Call Bob"]);
}

#[test]
fn without_a_linked_phone_the_phone_book_gives_no_rows() {
    let mut topics = calling();
    topics.0.insert("inbox.phone".into(), json!({"on": false}));
    assert!(found(&topics, "call bob").is_empty());
}

#[test]
fn a_bare_verb_lists_no_chat_call_or_number() {
    assert!(found(&calling(), "message").is_empty());
    assert!(found(&calling(), "call").is_empty());
    assert!(found(&calling(), "ring").is_empty());
}
