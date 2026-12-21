use serde_json::json;
use tokio::time::Instant;

use super::*;

const STATUS: u8 = 0x60;
const NOISE_CYCLE_AT: usize = 21;
const AMBIENT_LEVEL_AT: usize = 23;
const ANC_LEVEL_AT: usize = 24;
const BALANCE_AT: usize = 25;

fn noise_modes() -> Value {
    json!([
        {"key": "off", "name": "Off"},
        {"key": "anc", "name": "Noise canceling"},
        {"key": "ambient", "name": "Ambient sound"},
        {"key": "adaptive", "name": "Adaptive"},
    ])
}

fn equalizer_presets() -> Value {
    json!([
        {"key": "normal", "name": "Normal"},
        {"key": "bass_boost", "name": "Bass boost"},
        {"key": "soft", "name": "Soft"},
        {"key": "dynamic", "name": "Dynamic"},
        {"key": "clear", "name": "Clear"},
        {"key": "treble_boost", "name": "Treble boost"},
    ])
}

fn hold_options() -> Value {
    json!([
        {"key": "voice_assistant", "name": "Voice assistant"},
        {"key": "noise", "name": "Noise control"},
    ])
}

fn holding(left: Option<&str>, right: Option<&str>) -> Value {
    json!({
        "left": {"chosen": left, "options": hold_options()},
        "right": {"chosen": right, "options": hold_options()},
    })
}

fn every_switch_as_captured() -> Value {
    json!({
        "voice_detect": false,
        "siren_detect": false,
        "noise_with_one_earbud": false,
        "adjust_sound_to_fit": true,
        "pause_media": false,
        "in_ear_calls": true,
        "media_controls": true,
        "answer_calls": true,
        "decline_calls": true,
    })
}

fn with_one_more(choices: Value, key: &str, name: &str) -> Value {
    let Value::Array(mut choices) = choices else {
        panic!("a list of choices expected");
    };
    choices.push(json!({"key": key, "name": name}));
    Value::Array(choices)
}

#[test]
fn buds_still_connecting_list_each_choice_with_its_name_and_hold_no_value() {
    assert_eq!(
        connecting(BUDS4_PRO).view(),
        json!({
            "link": "connecting",
            "battery": {"single": null, "left": null, "right": null, "case": null},
            "charging": {"single": false, "left": false, "right": false, "case": false},
            "noise": {"chosen": null, "options": noise_modes()},
            "noise_cycle": {"left": null, "right": null, "modes": noise_modes(), "at_least": 2},
            "ambient_level": {"value": null, "max": 4},
            "anc_level": {"value": null, "max": 4},
            "balance": {"value": null, "max": 32},
            "eq": {"chosen": null, "options": equalizer_presets()},
            "touch_hold": holding(None, None),
            "switches": {},
            "about": [],
            "ringing": false,
        })
    );
}

#[test]
fn the_captured_buds4_pro_extended_status_makes_the_link_ready_with_its_values() {
    assert_eq!(
        ready(BUDS4_PRO).view(),
        json!({
            "link": "ready",
            "battery": {"single": null, "left": 70, "right": 89, "case": null},
            "charging": {"single": false, "left": false, "right": false, "case": false},
            "noise": {"chosen": "anc", "options": noise_modes()},
            "noise_cycle": {
                "left": ["anc", "ambient"],
                "right": ["anc", "adaptive"],
                "modes": noise_modes(),
                "at_least": 2,
            },
            "ambient_level": {"value": 2, "max": 4},
            "anc_level": {"value": 4, "max": 4},
            "balance": {"value": 16, "max": 32},
            "eq": {"chosen": "normal", "options": equalizer_presets()},
            "touch_hold": holding(Some("noise"), Some("noise")),
            "switches": every_switch_as_captured(),
            "about": [],
            "ringing": false,
        })
    );
}

#[test]
fn a_model_on_another_transport_is_unsupported_with_every_control_null() {
    let model = Model::known(Some(BUDS_PRO), "samsung-galaxy-buds-pro");
    let mut buds = Buds::connecting(model);
    assert_eq!(buds.view()["link"], "connecting");
    buds.identified(model);
    assert_eq!(
        buds.view(),
        json!({
            "link": "unsupported",
            "battery": {"single": null, "left": null, "right": null, "case": null},
            "charging": {"single": false, "left": false, "right": false, "case": false},
            "noise": null,
            "noise_cycle": null,
            "ambient_level": null,
            "anc_level": null,
            "balance": null,
            "eq": null,
            "touch_hold": null,
            "switches": null,
            "about": null,
            "ringing": false,
        })
    );
    assert!(!buds.wants_a_link());
    assert_eq!(buds.next_deadline(), None);
    assert_eq!(
        buds.set_request(Control::Equalizer, &json!("soft")),
        Err(Refused::UnsupportedModel)
    );
    assert_eq!(buds.ring_request(true), Err(Refused::UnsupportedModel));
    assert_eq!(buds.retry(), Err(Refused::UnsupportedModel));
    buds.link_lost(Instant::now());
    assert_eq!(buds.view()["link"], "unsupported");
}

#[test]
fn a_supported_model_stays_connecting_once_identified() {
    let mut buds = Buds::connecting(Model::known(None, ""));
    assert_eq!(buds.view()["noise"], Value::Null);
    buds.identified(Model::known(Some(BUDS3_PRO), ""));
    assert_eq!(buds.view()["link"], "connecting");
    assert_eq!(buds.view()["anc_level"], json!({"value": null, "max": 4}));
    assert!(buds.wants_a_link());
}

#[test]
fn a_buds3_pro_topic_has_the_anc_level_and_no_ambient_level_cycle_or_details() {
    assert_eq!(
        ready(BUDS3_PRO).view(),
        json!({
            "link": "ready",
            "battery": {"single": null, "left": 70, "right": 89, "case": null},
            "charging": {"single": false, "left": false, "right": false, "case": false},
            "noise": {"chosen": "anc", "options": noise_modes()},
            "noise_cycle": null,
            "ambient_level": null,
            "anc_level": {"value": 4, "max": 4},
            "balance": {"value": 16, "max": 32},
            "eq": {"chosen": "normal", "options": equalizer_presets()},
            "touch_hold": holding(Some("noise"), Some("noise")),
            "switches": {"voice_detect": false, "noise_with_one_earbud": false},
            "about": null,
            "ringing": false,
        })
    );
    let before_the_status = connecting(BUDS3_PRO).view();
    for absent in ["noise_cycle", "ambient_level", "about"] {
        assert_eq!(before_the_status[absent], Value::Null, "{absent}");
    }
    assert_eq!(
        before_the_status["anc_level"],
        json!({"value": null, "max": 4})
    );
    assert_eq!(before_the_status["switches"], json!({}));
}

#[test]
fn a_control_the_status_did_not_carry_is_left_out_of_the_topic() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_of(24));
    let view = buds.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["ambient_level"], json!({"value": 2, "max": 4}));
    assert_eq!(view["anc_level"], Value::Null);
    assert_eq!(view["balance"], Value::Null);
    assert_eq!(
        view["switches"],
        json!({
            "media_controls": true,
            "answer_calls": true,
            "decline_calls": true,
        })
    );
    buds.received(&extended_status_of(43));
    let view = buds.view();
    assert_eq!(view["anc_level"], json!({"value": 4, "max": 4}));
    assert_eq!(view["balance"], json!({"value": 16, "max": 32}));
    assert_eq!(view["switches"]["voice_detect"], false);
    assert_eq!(view["switches"]["in_ear_calls"], true);
    assert_eq!(view["switches"]["pause_media"], Value::Null);
}

#[test]
fn a_new_colour_of_a_known_product_gets_the_products_controls() {
    let not_listed = 0x016b;
    let mut buds = Buds::connecting(Model::known(None, "samsung-galaxy-buds4-pro"));
    buds.identified(Model::known(Some(not_listed), "samsung-galaxy-buds4-pro"));
    assert_eq!(buds.view()["link"], "connecting");
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(buds.view(), ready(BUDS4_PRO).view());
}

#[test]
fn a_cycle_the_status_did_not_carry_is_left_out_and_cannot_be_set() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_of(NOISE_CYCLE_AT));
    let view = buds.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["noise_cycle"], Value::Null);
    assert_eq!(view["switches"]["media_controls"], true);
    let left = Control::NoiseCycle(Side::Left);
    assert_eq!(
        buds.set_request(left, &json!(["off", "anc"])),
        Err(Refused::NotReported("noise_cycle_left"))
    );
}

#[test]
fn a_cycle_lists_only_modes_the_model_has() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_with(NOISE_CYCLE_AT, 0xf5));
    let view = buds.view();
    assert_eq!(
        view["noise_cycle"]["left"],
        json!(["off", "anc", "ambient", "adaptive"])
    );
    assert_eq!(view["noise_cycle"]["right"], json!(["off", "ambient"]));
    buds.received(&extended_status_with(NOISE_CYCLE_AT, 0x00));
    assert_eq!(buds.view()["noise_cycle"]["left"], json!([]));
}

#[test]
fn a_value_without_a_key_is_other_and_is_listed_so_it_can_be_shown() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_with(9, 7));
    assert_eq!(buds.view()["eq"]["chosen"], "other");
    assert_eq!(
        buds.view()["eq"]["options"],
        with_one_more(equalizer_presets(), "other", "Custom")
    );
    buds.received(&extended_status_with(12, 9));
    assert_eq!(buds.view()["noise"]["chosen"], "other");
    assert_eq!(
        buds.view()["noise"]["options"],
        with_one_more(noise_modes(), "other", "Other")
    );
    assert_eq!(buds.view()["eq"]["options"], equalizer_presets());
    buds.received(&extended_status_with(11, 0x52));
    assert_eq!(
        buds.view()["touch_hold"],
        json!({
            "left": {
                "chosen": "other",
                "options": with_one_more(hold_options(), "other", "Other"),
            },
            "right": {"chosen": "noise", "options": hold_options()},
        })
    );
}

#[test]
fn a_level_above_the_models_highest_is_shown_as_none() {
    let levels = [
        ("ambient_level", AMBIENT_LEVEL_AT, 4),
        ("anc_level", ANC_LEVEL_AT, 4),
        ("balance", BALANCE_AT, 32),
    ];
    for (key, at, max) in levels {
        let mut buds = connecting(BUDS4_PRO);
        buds.received(&extended_status_with(at, max));
        assert_eq!(buds.view()[key], json!({"value": max, "max": max}));
        buds.received(&extended_status_with(at, max + 1));
        assert_eq!(buds.view()[key], json!({"value": null, "max": max}));
    }
}

#[test]
fn a_mode_the_model_is_not_offered_is_still_listed_while_the_buds_hold_it() {
    let mut buds = connecting(BUDS2_PRO);
    buds.received(&extended_status_with(12, 3));
    assert_eq!(buds.view()["noise"]["chosen"], "adaptive");
    assert_eq!(buds.view()["noise"]["options"], noise_modes());
}

#[test]
fn a_status_brings_battery_and_charging_and_keeps_the_settings() {
    let mut buds = ready(BUDS4_PRO);
    let status = frame::encoded(STATUS, &[1, 80, 75, 1, 1, 0x13, 60, 0x14]);
    buds.received(&frame_in(&status));
    let view = buds.view();
    assert_eq!(
        view["battery"],
        json!({"single": null, "left": 80, "right": 75, "case": 60})
    );
    assert_eq!(
        view["charging"],
        json!({"single": false, "left": true, "right": true, "case": false})
    );
    assert_eq!(view["link"], "ready");
    assert_eq!(view["noise"]["chosen"], "anc");
}
