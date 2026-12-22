use serde_json::json;

use super::*;
use crate::message::Request;

const UNSET_PRESET: u16 = 0xfefe;

fn frame_of(key: &str) -> Vec<u8> {
    let preset = Preset::by_key(key).unwrap();
    Request::SetEqualizer(preset).frame().unwrap()
}

#[test]
fn the_signature_preset_is_framed_as_recorded() {
    assert_eq!(
        frame_of("signature"),
        [
            0x08, 0xee, 0x00, 0x00, 0x00, 0x02, 0x81, 0x14, 0x00, 0x00, 0x00, 0x78, 0x78, 0x78,
            0x78, 0x78, 0x78, 0x78, 0x78, 0x4d,
        ]
    );
}

#[test]
fn the_treble_reducer_preset_is_framed_as_recorded() {
    assert_eq!(
        frame_of("treble_reducer"),
        [
            0x08, 0xee, 0x00, 0x00, 0x00, 0x02, 0x81, 0x14, 0x00, 0x15, 0x00, 0x78, 0x78, 0x78,
            0x64, 0x5a, 0x50, 0x50, 0x3c, 0xa4,
        ]
    );
}

#[test]
fn the_ids_run_to_the_last_preset_without_rock() {
    let ids: Vec<u16> = PRESETS.iter().map(|preset| preset.id).collect();
    let expected: Vec<u16> = (0x00..=0x15).filter(|id| *id != 0x11).collect();
    assert_eq!(ids, expected);
}

#[test]
fn every_key_is_its_own() {
    let mut unique: Vec<&str> = keys().collect();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), PRESETS.len());
}

#[test]
fn rock_is_named_and_listed_while_held_but_cannot_be_set() {
    assert_eq!(Preset::by_key("rock"), None);
    let shown = view(0x11);
    assert_eq!(shown["chosen"], "rock");
    let options = shown["options"].as_array().unwrap();
    assert_eq!(options.len(), PRESETS.len() + 1);
    assert_eq!(
        options.last(),
        Some(&json!({"key": "rock", "name": "Rock"}))
    );
}

#[test]
fn a_curve_of_the_owners_own_is_listed_as_custom() {
    assert_eq!(Preset::by_key("other"), None);
    let shown = view(UNSET_PRESET);
    assert_eq!(shown["chosen"], "other");
    let options = shown["options"].as_array().unwrap();
    assert_eq!(options.len(), PRESETS.len() + 1);
    assert_eq!(
        options.last(),
        Some(&json!({"key": "other", "name": "Custom"}))
    );
}

#[test]
fn a_known_preset_adds_nothing_to_the_list() {
    let shown = view(0x0e);
    assert_eq!(shown["chosen"], "piano");
    assert_eq!(shown["options"].as_array().unwrap().len(), 21);
}
