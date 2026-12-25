use serde_json::json;

use super::super::phone::PhoneState;
use super::super::view::Service;
use super::*;

fn connected(name: &str) -> Service {
    let mut props = Map::new();
    props.insert("State".into(), CONNECTED.into());
    Service {
        name: name.into(),
        bus: String::new(),
        props,
    }
}

#[test]
fn view_lines_carry_their_shortcut_and_what_they_create() {
    let names = [
        "Slack",
        "Gmail",
        "WhatsApp",
        "Telegram",
        "Slack2",
        "Gmail2",
        "WhatsApp2",
        "Telegram2",
        "Slack3",
    ];
    let services: Vec<Service> = names.into_iter().map(connected).collect();
    let refs: Vec<&Service> = services.iter().collect();
    let lines: Vec<Value> = views(&refs, "", &BTreeSet::new())
        .into_iter()
        .flatten()
        .collect();
    let keys: Vec<&str> = lines.iter().map(|l| l["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", ""]);
    let accounts: Vec<&str> = lines
        .iter()
        .filter(|l| l["account"] == true)
        .map(|l| l["view"].as_str().unwrap())
        .collect();
    assert_eq!(accounts, names);
    assert!(lines.iter().all(|l| l["account"].is_boolean()));
    let creates = |view: &str| {
        lines
            .iter()
            .find(|l| l["view"] == view)
            .map(|l| l["creates"].clone())
            .unwrap()
    };
    assert_eq!(creates(YOU), json!([]));
    let status_text =
        |view: &str| lines.iter().find(|l| l["view"] == view).unwrap()["status_text"].clone();
    assert_eq!(
        (status_text("WhatsApp"), status_text("Telegram")),
        (json!(true), json!(false))
    );
    assert_eq!(creates(ALL), json!([]));
    assert_eq!(creates("WhatsApp"), json!([]));
    assert_eq!(
        creates("Gmail"),
        json!([{"label": "New mail", "action": "new_mail"}])
    );
    assert_eq!(
        creates("Slack2"),
        json!([{"label": "New channel", "action": "new_channel"},
                   {"label": "Browse channels", "action": "browse"}])
    );
    let finds = |view: &str| lines.iter().find(|l| l["view"] == view).unwrap()["finds"].clone();
    assert_eq!(
        (finds("Slack"), finds("Gmail"), finds("Telegram")),
        (json!(true), json!(true), json!(false))
    );
}

#[test]
fn an_account_not_connected_has_no_shortcut() {
    let mut waiting = connected("Gmail");
    waiting.props.insert("State".into(), "sign-in".into());
    let services = [connected("WhatsApp"), waiting, connected("Slack")];
    let refs: Vec<&Service> = services.iter().collect();
    let keys = shortcuts(&refs, &BTreeSet::new());
    assert_eq!(keys.get("WhatsApp"), Some(&"2"));
    assert_eq!(keys.get("Slack"), Some(&"3"));
    assert_eq!(keys.get("Gmail"), None);
}

#[test]
fn the_calls_line_shows_while_a_phone_can_call_and_counts_its_missed_calls() {
    let phone = |linked: bool, missed: u32| {
        PhoneState::of(
            "Phone",
            &json!({"linked": linked, "missed": missed, "sims": [{"id": "s1", "label": "SIM 1"}]}),
        )
    };
    let lines = calls_lines(phone(true, 3).as_ref());
    assert_eq!(lines.len(), 2);
    assert!(lines[0].is_none());
    let line = lines[1].as_ref().unwrap();
    assert_eq!(
        (
            &line["view"],
            &line["name"],
            &line["unread"],
            &line["in_all"]
        ),
        (&json!("calls"), &json!("Calls"), &json!("3"), &json!(false))
    );
    assert_eq!(line["account"], false);
    assert_eq!(
        calls_lines(phone(true, 0).as_ref())[1].as_ref().unwrap()["unread"],
        ""
    );
    assert!(calls_lines(phone(false, 3).as_ref()).is_empty());
    assert!(calls_lines(None).is_empty());
}
