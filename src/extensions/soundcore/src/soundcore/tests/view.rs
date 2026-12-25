use super::*;

const REDACTED_SERIAL: &str = "0000000000000000";

fn line(key: &str, name: &str, value: &str) -> Value {
    json!({"key": key, "name": name, "value": value})
}

fn about(firmware: &str) -> Value {
    json!([
        line("firmware", "Firmware version", firmware),
        line("serial", "Serial number", REDACTED_SERIAL),
    ])
}

fn noise(mode: &str) -> Value {
    json!({"chosen": mode, "options": [
        {"key": "anc", "name": "Noise cancellation"},
        {"key": "transparency", "name": "Transparency"},
        {"key": "normal", "name": "Normal"},
    ]})
}

fn not_charging() -> Value {
    json!({"single": false, "left": false, "right": false, "case": false})
}

fn pair_levels(left: u32, right: u32, case: Option<u32>) -> Value {
    json!({"single": null, "left": left, "right": right, "case": case})
}

#[test]
fn the_life_q30_shows_its_capture() {
    let mut view = life_q30().view();
    let eq = view["eq"].take();
    assert_eq!(eq["chosen"], "other");
    let options = eq["options"].as_array().unwrap();
    assert_eq!(options.len(), 22);
    assert_eq!(options[21], json!({"key": "other", "name": "Custom"}));
    let expected = json!({
        "link": "ready",
        "battery": {"single": 100, "left": null, "right": null, "case": null},
        "charging": not_charging(),
        "noise": noise("normal"),
        "anc_scene": null,
        "anc_level": null,
        "eq": null,
        "switches": {},
        "about": about("02.30"),
        "ringing": false,
    });
    assert_eq!(view, expected);
}

#[test]
fn the_liberty_4_nc_shows_its_capture() {
    let expected = json!({
        "link": "ready",
        "battery": pair_levels(40, 80, Some(40)),
        "charging": not_charging(),
        "noise": noise("anc"),
        "anc_scene": null,
        "anc_level": {"value": 4, "max": 4},
        "eq": null,
        "switches": {
            "adaptive_anc": false,
            "wind_noise": true,
            "touch_tone": true,
            "wear_detection": false,
            "wearing_tone": false,
        },
        "about": about("05.88"),
        "ringing": false,
    });
    assert_eq!(liberty_4_nc().view(), expected);
}

#[test]
fn the_liberty_3_pro_in_normal_mode_shows_only_its_flags() {
    let expected = json!({
        "link": "ready",
        "battery": pair_levels(80, 80, Some(80)),
        "charging": not_charging(),
        "noise": noise("normal"),
        "anc_scene": null,
        "anc_level": null,
        "eq": null,
        "switches": {"touch_tone": true, "wear_detection": true, "wearing_tone": false},
        "about": about("04.96"),
        "ringing": false,
    });
    assert_eq!(liberty_3_pro().view(), expected);
}

#[test]
fn the_life_p3_shows_battery_and_about_alone() {
    let expected = json!({
        "link": "ready",
        "battery": pair_levels(80, 80, None),
        "charging": not_charging(),
        "noise": null,
        "anc_scene": null,
        "anc_level": null,
        "eq": null,
        "switches": {},
        "about": about("02.61"),
        "ringing": false,
    });
    assert_eq!(life_p3().view(), expected);
}

#[test]
fn a_battery_only_pair_shows_its_battery_from_the_state_reply() {
    let mut accessory = ready("", P40I_SERVICE, P40I_STATE);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"], pair_levels(80, 40, None));
    assert_eq!(view["charging"], not_charging());
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["switches"], json!({}));
    assert_eq!(view["about"], about("01.67"));
    push(&mut accessory, command::BATTERY_LEVEL, &[3, 4, 2]);
    assert_eq!(accessory.view()["battery"], pair_levels(60, 80, Some(40)));
}

#[test]
fn battery_only_headphones_show_their_level_from_the_state_reply() {
    let mut accessory = ready("", SPACE_ONE_SERVICE, SPACE_ONE_STATE);
    let levels = json!({"single": 100, "left": null, "right": null, "case": null});
    assert_eq!(accessory.view()["battery"], levels);
    assert_eq!(accessory.view()["switches"], json!({}));
    push(&mut accessory, command::BATTERY_LEVEL, &[2]);
    assert_eq!(accessory.view()["battery"]["single"], 40);
}

#[test]
fn a_state_reply_that_does_not_fit_leaves_the_battery_to_the_pushes() {
    let mut accessory = ready("", P40I_SERVICE, LIFE_Q30_STATE);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    let levels = json!({"single": null, "left": null, "right": null, "case": null});
    assert_eq!(view["battery"], levels);
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["switches"], json!({}));
    assert_eq!(view["about"], json!([]));
    push(&mut accessory, command::BATTERY_LEVEL, &[3, 4, 2]);
    assert_eq!(accessory.view()["battery"], pair_levels(60, 80, Some(40)));
}

#[test]
fn no_control_is_shown_before_the_link_is_ready() {
    let view = connected("", LIBERTY_4_NC_SERVICE).view();
    for key in ["noise", "anc_scene", "anc_level", "eq"] {
        assert_eq!(view[key], Value::Null, "{key}");
    }
    assert_eq!(view["switches"], json!({}));
}

#[test]
fn pushes_replace_the_battery_and_which_buds_are_there() {
    let mut accessory = liberty_4_nc();
    push(&mut accessory, command::BATTERY_LEVEL, &[5, 1]);
    push(&mut accessory, command::BATTERY_CHARGING, &[0, 1]);
    let view = accessory.view();
    assert_eq!(view["battery"], pair_levels(100, 20, Some(40)));
    assert_eq!(view["charging"]["right"], true);
    push(&mut accessory, command::TWS_STATUS, &[0, 0]);
    let view = accessory.view();
    assert_eq!(view["battery"]["left"], 100);
    assert_eq!(view["battery"]["right"], Value::Null);
    assert_eq!(view["charging"]["right"], false);
}

#[test]
fn buds_on_different_firmware_are_listed_apart() {
    let state = patched(LIBERTY_4_NC_STATE, 15, b'9');
    let view = ready("", LIBERTY_4_NC_SERVICE, &state).view();
    let expected = json!([
        line("firmware_left", "Firmware version (left)", "05.88"),
        line("firmware_right", "Firmware version (right)", "05.89"),
        line("serial", "Serial number", REDACTED_SERIAL),
    ]);
    assert_eq!(view["about"], expected);
}
