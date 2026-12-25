use serde_json::json;

use super::row;
use crate::modules::launcher::calc;
use crate::modules::launcher::settings::Phone;

fn phone() -> Phone {
    Phone {
        device_name: "Pixel".into(),
    }
}

#[test]
fn asking_for_a_call_puts_the_number_above_everything() {
    let found = row("call 555 0100", Some(&phone())).unwrap();
    assert_eq!(found.title, "Call 555 0100");
    assert_eq!(found.sub, "on Pixel");
    assert!(found.score > calc::SCORE);
    assert_eq!(
        found.act.unwrap().wire()["steps"][0],
        json!({"do": "inbox.call_number", "args": {"number": "5550100"}})
    );
    assert_eq!(row("dial 911", Some(&phone())).unwrap().title, "Call 911");
    assert_eq!(
        row("Ring *121#", Some(&phone())).unwrap().title,
        "Call *121#"
    );
}

#[test]
fn a_bare_number_needs_a_whole_phone_number_and_stays_below_the_calculator() {
    assert_eq!(row("911", Some(&phone())), None);
    assert_eq!(row("555-0100", Some(&phone())), None);
    let found = row("555-010-0100", Some(&phone())).unwrap();
    assert!(found.score < calc::SCORE);
    assert!(row("+1 555 0100", Some(&phone())).is_some());
}

#[test]
fn dates_addresses_and_big_numbers_are_no_call_rows() {
    for typed in [
        "2026-12-22",
        "192.0.2.117",
        "3.14159265358",
        "1000000",
        "1,000,000",
        "*121#",
    ] {
        assert_eq!(row(typed, Some(&phone())), None, "{typed}");
    }
}

#[test]
fn without_a_phone_there_is_no_call_row() {
    assert_eq!(row("call 555 0100", None), None);
}
