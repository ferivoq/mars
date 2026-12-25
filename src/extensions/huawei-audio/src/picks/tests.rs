use serde_json::json;

use super::*;

const NAMED: &[Choice<u8>] = &[
    Choice::new(2, "bass", "Bass"),
    Choice::new(1, "flat", "Flat"),
];

fn keys_of(picks: &[Pick]) -> Vec<&str> {
    picks.iter().map(|pick| pick.key.as_str()).collect()
}

#[test]
fn every_named_choice_is_a_pick_in_the_listed_order() {
    assert_eq!(keys_of(&every(NAMED)), ["bass", "flat"]);
}

#[test]
fn only_the_codes_the_device_offers_are_picks() {
    let picks = offered(NAMED, &[1, 7], Unnamed::LeftOut);
    assert_eq!(keys_of(&picks), ["flat"]);
    assert!(offered(NAMED, &[], Unnamed::LeftOut).is_empty());
}

#[test]
fn an_offered_preset_without_a_name_is_numbered_once() {
    let picks = offered(NAMED, &[1, 20, 20], Unnamed::NumberedPresets);
    assert_eq!(keys_of(&picks), ["flat", "preset_20"]);
    assert_eq!(picks[1].name, "Preset 20");
    assert_eq!(code_of(&picks, "preset_20"), Some(20));
}

#[test]
fn a_key_that_is_not_among_the_picks_has_no_code() {
    let picks = every(NAMED);
    assert_eq!(code_of(&picks, "flat"), Some(1));
    assert_eq!(code_of(&picks, "loud"), None);
}

#[test]
fn a_part_names_the_held_choice_among_its_options() {
    let options = json!([{"key": "bass", "name": "Bass"}, {"key": "flat", "name": "Flat"}]);
    let held = json!({"control": "eq", "name": "", "chosen": "flat", "options": options});
    assert_eq!(part("eq", "", &every(NAMED), Some(1)), held);
    let unknown = json!({"control": "eq", "name": "", "chosen": null, "options": options});
    assert_eq!(part("eq", "", &every(NAMED), None), unknown);
}

#[test]
fn a_held_code_that_is_no_option_shows_as_other() {
    let part = part("eq", "", &every(NAMED), Some(9));
    assert_eq!(part["chosen"], "other");
    assert_eq!(part["options"][2], json!({"key": "other", "name": "Other"}));
}
