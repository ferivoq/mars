use serde_json::json;

use super::*;

const MODES: &[Choice<u8>] = &[
    Choice::new(0, "off", "Off"),
    Choice::new(1, "on", "On"),
    Choice::new(2, "auto", "Automatic"),
];

fn offered() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODES[..2].iter().map(|choice| (choice.key, choice.name))
}

#[test]
fn a_choice_is_found_by_its_wire_value_or_its_key() {
    assert_eq!(by_wire(MODES, 2).map(|choice| choice.key), Some("auto"));
    assert_eq!(by_key(MODES, "on").map(|choice| choice.wire), Some(1));
    assert_eq!(by_wire(MODES, 9), None);
}

#[test]
fn a_held_choice_that_is_offered_is_chosen_from_the_offered_list() {
    let held = Held::Named {
        key: "on",
        name: "On",
    };
    assert_eq!(
        view(offered(), held),
        json!({"chosen": "on", "options": [
            {"key": "off", "name": "Off"},
            {"key": "on", "name": "On"},
        ]})
    );
}

#[test]
fn a_held_choice_that_is_not_offered_is_listed_while_it_is_held() {
    let held = Held::Named {
        key: "auto",
        name: "Automatic",
    };
    let shown = view(offered(), held);
    assert_eq!(shown["chosen"], "auto");
    assert_eq!(
        shown["options"][2],
        json!({"key": "auto", "name": "Automatic"})
    );
}

#[test]
fn a_choice_held_is_named_by_its_own_key_and_name() {
    assert_eq!(
        MODES[2].held(),
        Held::Named {
            key: "auto",
            name: "Automatic"
        }
    );
}

#[test]
fn a_held_value_without_a_name_is_shown_as_other() {
    let shown = view(offered(), Held::Unnamed);
    assert_eq!(shown["chosen"], "other");
    assert_eq!(
        shown["options"][2],
        json!({"key": "other", "name": "Other"})
    );
}

#[test]
fn nothing_is_chosen_before_the_accessory_reports() {
    let shown = view(offered(), Held::Unreported);
    assert_eq!(shown["chosen"], json!(null));
    assert_eq!(shown["options"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_table_view_names_a_held_wire_value_from_the_table_and_an_unknown_one_as_given() {
    let shown = table_view(MODES, |choice| choice.wire < 2, Some(2), Held::Unnamed);
    assert_eq!(shown["chosen"], "auto");
    assert_eq!(shown["options"].as_array().map(Vec::len), Some(3));
    let custom = Held::Named {
        key: "other",
        name: "Custom",
    };
    let shown = table_view(MODES, |_| true, Some(9), custom);
    assert_eq!(
        shown["options"][3],
        json!({"key": "other", "name": "Custom"})
    );
    assert_eq!(
        table_view(MODES, |_| true, None, custom)["chosen"],
        json!(null)
    );
}

#[test]
fn the_keys_a_control_takes_are_listed_for_its_refusal() {
    assert_eq!(keys(MODES.iter().map(|choice| choice.key)), "off, on, auto");
}
