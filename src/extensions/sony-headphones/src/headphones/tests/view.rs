use super::*;

fn choice(key: &str, name: &str) -> Value {
    json!({"key": key, "name": name})
}

#[test]
fn a_full_wh_1000xm3_session_shows_what_it_reported() {
    let view = ready_xm3().view();
    assert_eq!(view["link"], "ready");
    let battery = json!({"left": null, "right": null, "case": null, "single": 100});
    assert_eq!(view["battery"], battery);
    let charging = json!({"left": false, "right": false, "case": false, "single": false});
    assert_eq!(view["charging"], charging);
    assert_eq!(view["noise"]["chosen"], "anc");
    let modes = json!([
        choice("off", "Off"),
        choice("anc", "Noise canceling"),
        choice("wind", "Wind noise reduction"),
        choice("ambient", "Ambient sound"),
    ]);
    assert_eq!(view["noise"]["options"], modes);
    assert_eq!(view["ambient_level"], json!({"value": 0, "max": 20}));
    assert_eq!(view["eq"]["chosen"], "off");
    assert_eq!(view["eq"]["options"].as_array().map(Vec::len), Some(12));
    assert_eq!(view["eq_bands"], Value::Null);
    assert_eq!(view["auto_power_off"]["chosen"], "5_min");
    let times = json!([
        choice("never", "Never"),
        choice("5_min", "After 5 minutes"),
        choice("30_min", "After 30 minutes"),
        choice("60_min", "After 1 hour"),
        choice("180_min", "After 3 hours"),
    ]);
    assert_eq!(view["auto_power_off"]["options"], times);
    assert_eq!(view["speak_to_chat_sensitivity"], Value::Null);
    assert_eq!(view["speak_to_chat_timeout"], Value::Null);
    assert_eq!(view["voice_guidance_volume"], Value::Null);
    let switches = json!({
        "focus_on_voice": false,
        "upscaling": true,
        "voice_guidance": true,
        "touch_controls": true,
    });
    assert_eq!(view["switches"], switches);
    let about = json!([
        {"key": "model", "name": "Model", "value": "WH-1000XM3"},
        {"key": "firmware", "name": "Software version", "value": "4.5.2"},
        {"key": "codec", "name": "Audio codec", "value": "LDAC"},
    ]);
    assert_eq!(view["about"], about);
    assert_eq!(view["ringing"], false);
}

#[test]
fn a_full_wf_1000xm5_session_shows_what_it_reported() {
    let view = ready_xm5().view();
    assert_eq!(view["link"], "ready");
    let battery = json!({"left": null, "right": 100, "case": 53, "single": null});
    assert_eq!(view["battery"], battery);
    assert_eq!(view["noise"]["chosen"], "off");
    assert_eq!(view["noise"]["options"].as_array().map(Vec::len), Some(3));
    assert_eq!(view["ambient_level"], json!({"value": 20, "max": 20}));
    let eq = json!({
        "chosen": "manual",
        "options": [choice("off", "Off"), choice("manual", "Manual")],
    });
    assert_eq!(view["eq"], eq);
    let apo = json!({
        "chosen": "taken_off",
        "options": [choice("never", "Never"), choice("taken_off", "When taken off")],
    });
    assert_eq!(view["auto_power_off"], apo);
    assert_eq!(view["speak_to_chat_sensitivity"]["chosen"], "auto");
    assert_eq!(view["speak_to_chat_timeout"]["chosen"], "short");
    assert_eq!(view["voice_guidance_volume"], json!({"value": 2, "max": 4}));
    let switches = json!({
        "focus_on_voice": false,
        "upscaling": true,
        "speak_to_chat": false,
        "pause_when_taken_off": true,
        "voice_guidance": true,
        "capture_voice": false,
    });
    assert_eq!(view["switches"], switches);
    let about = json!([
        {"key": "model", "name": "Model", "value": "WF-1000XM5"},
        {"key": "firmware", "name": "Software version", "value": "6.1.0"},
        {"key": "codec", "name": "Audio codec", "value": "AAC"},
        {"key": "multipoint", "name": "Connect to 2 devices at once", "value": "On"},
    ]);
    assert_eq!(view["about"], about);
}

fn band(number: usize, name: &str, value: u8, max: u8) -> Value {
    let control = format!("eq_band_{number}");
    json!({"control": control, "name": name, "value": value, "max": max})
}

#[test]
fn six_equalizer_values_are_clear_bass_and_five_bands() {
    let bands = json!([
        band(1, "Clear Bass", 20, 20),
        band(2, "400 Hz", 11, 20),
        band(3, "1 kHz", 10, 20),
        band(4, "2.5 kHz", 13, 20),
        band(5, "6.3 kHz", 9, 20),
        band(6, "16 kHz", 12, 20),
    ]);
    assert_eq!(ready_xm5().view()["eq_bands"], bands);
}

#[test]
fn ten_equalizer_values_are_the_ten_bands_of_the_linkbuds_clip() {
    let replies: Replies = |query| match query {
        Query::Functions(Table::One) => Some(vec![0x07, 0x00, 0x01, 0x50, 0xff]),
        Query::EqOffer(_) => Some(frame_in(LINKBUDS_CLIP_EQ_OFFER_FRAME).payload),
        Query::Eq(_) => Some(frame_in(LINKBUDS_CLIP_EQ_SOFT_FRAME).payload),
        other => xm5_replies(other),
    };
    let mut headphones = connecting("sony-linkbuds-s", SERVICE_V2);
    talk(&mut headphones, replies);
    let view = headphones.view();
    assert_eq!(view["eq"]["chosen"], "soft");
    let bands = view["eq_bands"].as_array().expect("ten bands");
    assert_eq!(bands.len(), 10);
    assert_eq!(bands[0], band(1, "31 Hz", 3, 12));
    assert_eq!(bands[9], band(10, "16 kHz", 3, 12));
    let request = set(&mut headphones, "eq_band_10", &json!(12)).expect("a set it takes");
    let payload = vec![0x58, 0x00, 0xa0, 10, 3, 4, 5, 7, 7, 7, 6, 6, 4, 12];
    assert_eq!(payload_of_set(request), (Table::One, payload));
}

#[test]
fn a_preset_without_a_name_is_shown_as_custom() {
    let mut headphones = ready_xm5();
    headphones.received(&data(Table::One, 0, &[0x59, 0x00, 0x99, 0x00]));
    let view = headphones.view();
    assert_eq!(view["eq"]["chosen"], "other");
    let options = view["eq"]["options"].as_array().expect("options");
    assert_eq!(options.last(), Some(&choice("other", "Custom")));
    assert_eq!(view["eq_bands"], Value::Null);
}

#[test]
fn a_timed_power_off_held_on_v2_is_listed_but_cannot_be_set() {
    let mut headphones = ready_xm5();
    headphones.received(&data(Table::One, 0, &[0x29, 0x05, 0x01, 0x00]));
    let view = headphones.view();
    assert_eq!(view["auto_power_off"]["chosen"], "30_min");
    let options = view["auto_power_off"]["options"]
        .as_array()
        .expect("options");
    assert_eq!(options.len(), 3);
    assert!(set(&mut headphones, "auto_power_off", &json!("30_min")).is_err());
}

#[test]
fn a_noise_reply_of_an_unread_shape_takes_the_noise_rows_away() {
    let mut headphones = ready_xm5();
    headphones.received(&data(Table::One, 0, &[0x69, 0x17, 1, 1, 0, 2, 0, 20]));
    let view = headphones.view();
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["ambient_level"], Value::Null);
    assert!(view["switches"].get("focus_on_voice").is_none());
}
