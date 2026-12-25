use super::*;

const NC_HELD: [u8; 7] = [0x00, 0x50, 0x01, 0x00, 0x01, 0x01, 0x03];
const NC_MANUAL_STRENGTH_AT: usize = 127;
const NC_TOUCH_TONE_AT: usize = 144;

fn modes_frame(body: &[u8]) -> Vec<u8> {
    frame::to_device(command::SET_SOUND_MODES, body)
}

fn nc_with(at: usize, byte: u8) -> Vec<u8> {
    let mut body = NC_HELD;
    body[at] = byte;
    modes_frame(&body)
}

fn bad(control: &'static str, takes: &str) -> Refused {
    Refused::BadValue {
        control,
        takes: takes.to_string(),
    }
}

fn is_bad_value(refused: &Result<Request, Refused>) -> bool {
    matches!(*refused, Err(Refused::BadValue { .. }))
}

#[test]
fn a_noise_mode_is_held_until_the_device_says_otherwise() {
    let mut accessory = liberty_4_nc();
    let sent = apply(&mut accessory, "noise", &json!("transparency"));
    assert_eq!(sent, nc_with(0, 1));
    let view = accessory.view();
    assert_eq!(view["noise"]["chosen"], "transparency");
    assert_eq!(view["anc_level"], Value::Null);
    assert_eq!(view["switches"]["vocal_mode"], true);
    assert_eq!(view["switches"].get("adaptive_anc"), None);
    push(&mut accessory, command::SOUND_MODES_CHANGED, &NC_HELD);
    let view = accessory.view();
    assert_eq!(view["noise"]["chosen"], "anc");
    assert_eq!(view["switches"].get("vocal_mode"), None);
    assert_eq!(view["anc_level"]["value"], 4);
}

#[test]
fn a_strength_is_sent_one_step_up_in_the_high_half() {
    for (level, byte) in [(0, 0x10), (2, 0x30), (4, 0x50)] {
        let mut accessory = liberty_4_nc();
        let sent = apply(&mut accessory, "anc_level", &json!(level));
        assert_eq!(sent, nc_with(1, byte));
        assert_eq!(accessory.view()["anc_level"]["value"], level);
    }
}

#[test]
fn a_strength_keeps_the_low_half_as_held() {
    let state = patched(LIBERTY_4_NC_STATE, NC_MANUAL_STRENGTH_AT, 0x53);
    let mut accessory = ready("", LIBERTY_4_NC_SERVICE, &state);
    let sent = apply(&mut accessory, "anc_level", &json!(0));
    assert_eq!(sent, nc_with(1, 0x13));
}

#[test]
fn adaptive_noise_cancellation_takes_the_strength_away() {
    let mut accessory = liberty_4_nc();
    let sent = apply(&mut accessory, "adaptive_anc", &json!(true));
    assert_eq!(sent, nc_with(3, 1));
    assert_eq!(accessory.view()["switches"]["adaptive_anc"], true);
    assert_eq!(accessory.view()["anc_level"], Value::Null);
    assert_eq!(
        set(&accessory, "anc_level", &json!(1)),
        Err(Refused::NotWhile("noise cancellation is adaptive"))
    );
}

#[test]
fn wind_noise_and_vocal_mode_are_sent_as_their_bytes() {
    let mut accessory = liberty_4_nc();
    let sent = apply(&mut accessory, "wind_noise", &json!(false));
    assert_eq!(sent, nc_with(4, 0));
    assert_eq!(accessory.view()["switches"]["wind_noise"], false);
    push(
        &mut accessory,
        command::SOUND_MODES_CHANGED,
        &[1, 0x50, 1, 0, 1, 1, 3],
    );
    let sent = apply(&mut accessory, "vocal_mode", &json!(false));
    assert_eq!(sent, modes_frame(&[1, 0x50, 0, 0, 1, 1, 3]));
    assert_eq!(accessory.view()["switches"]["vocal_mode"], false);
}

#[test]
fn each_flag_is_sent_with_its_own_command_and_held() {
    let flags = [
        ("touch_tone", command::SET_TOUCH_TONE, false),
        ("wear_detection", command::SET_WEAR_DETECTION, true),
        ("wearing_tone", command::SET_WEARING_TONE, true),
    ];
    for (word, id, on) in flags {
        let mut accessory = liberty_4_nc();
        let sent = apply(&mut accessory, word, &json!(on));
        assert_eq!(sent, frame::to_device(id, &[u8::from(on)]));
        assert_eq!(accessory.view()["switches"][word], on);
    }
}

#[test]
fn the_q30_offers_a_scene_once_it_cancels_noise() {
    let mut accessory = life_q30();
    assert_eq!(
        set(&accessory, "anc_scene", &json!("indoor")),
        Err(Refused::NotWhile("noise cancellation is off"))
    );
    let sent = apply(&mut accessory, "noise", &json!("anc"));
    assert_eq!(sent, modes_frame(&[0, 0, 1, 0]));
    assert_eq!(accessory.view()["anc_scene"]["chosen"], "transport");
    let sent = apply(&mut accessory, "anc_scene", &json!("indoor"));
    assert_eq!(sent, modes_frame(&[0, 2, 1, 0]));
    assert_eq!(accessory.view()["anc_scene"]["chosen"], "indoor");
    push(&mut accessory, command::SOUND_MODES_CHANGED, &[1, 1, 0, 0]);
    assert_eq!(accessory.view()["noise"]["chosen"], "transparency");
    assert_eq!(accessory.view()["anc_scene"], Value::Null);
}

#[test]
fn a_q30_preset_is_sent_and_held() {
    let mut accessory = life_q30();
    let sent = apply(&mut accessory, "eq", &json!("signature"));
    let body = [0, 0, 120, 120, 120, 120, 120, 120, 120, 120];
    assert_eq!(sent, frame::to_device(command::SET_EQUALIZER, &body));
    let eq = accessory.view()["eq"].clone();
    assert_eq!(eq["chosen"], "signature");
    assert_eq!(eq["options"].as_array().unwrap().len(), 21);
}

#[test]
fn the_liberty_3_pro_has_three_strengths() {
    let mut accessory = liberty_3_pro();
    let sent = apply(&mut accessory, "noise", &json!("anc"));
    assert_eq!(sent, modes_frame(&[0, 0x30, 0, 0, 1, 1]));
    assert_eq!(accessory.view()["anc_level"], json!({"value": 2, "max": 2}));
    let sent = apply(&mut accessory, "anc_level", &json!(0));
    assert_eq!(sent, modes_frame(&[0, 0x10, 0, 0, 1, 1]));
    assert_eq!(
        set(&accessory, "anc_level", &json!(3)),
        Err(bad("anc_level", "a level from 0 to 2"))
    );
}

#[test]
fn a_value_of_the_wrong_kind_or_an_unknown_key_is_refused() {
    let accessory = liberty_4_nc();
    assert_eq!(
        set(&accessory, "noise", &json!("loud")),
        Err(bad("noise", "one of anc, transparency, normal"))
    );
    assert_eq!(
        set(&accessory, "touch_tone", &json!(1)),
        Err(bad("touch_tone", "true or false"))
    );
    for value in [json!(5), json!(-1), json!(1.5), json!("2"), Value::Null] {
        assert!(
            is_bad_value(&set(&accessory, "anc_level", &value)),
            "{value}"
        );
    }
    assert!(is_bad_value(&set(&accessory, "noise", &json!(0))));
    assert!(is_bad_value(&set(&accessory, "wind_noise", &json!("on"))));
    let q30 = life_q30();
    for value in [json!("rock"), json!("other"), json!(0)] {
        assert!(is_bad_value(&set(&q30, "eq", &value)), "{value}");
    }
}

#[test]
fn a_control_is_refused_outside_the_state_that_offers_it() {
    let refusals = [
        (liberty_4_nc(), "vocal_mode", "transparency is off"),
        (
            liberty_3_pro(),
            "wind_noise",
            "noise cancellation and transparency are off",
        ),
        (liberty_3_pro(), "anc_level", "noise cancellation is off"),
        (liberty_3_pro(), "adaptive_anc", "noise cancellation is off"),
    ];
    for (accessory, word, phrase) in refusals {
        assert_eq!(
            set(&accessory, word, &json!(true)),
            Err(Refused::NotWhile(phrase)),
            "{word}"
        );
    }
}

#[test]
fn transportation_noise_cancellation_offers_neither_adaptive_nor_strength() {
    let mut accessory = liberty_4_nc();
    let transportation = [0, 0x50, 1, 2, 1, 1, 3];
    push(
        &mut accessory,
        command::SOUND_MODES_CHANGED,
        &transportation,
    );
    let phrase = "noise cancellation is neither manual nor adaptive";
    assert_eq!(
        set(&accessory, "adaptive_anc", &json!(true)),
        Err(Refused::NotWhile(phrase))
    );
    assert_eq!(
        set(&accessory, "anc_level", &json!(1)),
        Err(Refused::NotWhile(phrase))
    );
}

#[test]
fn a_transparency_with_no_name_leaves_vocal_mode_unreported() {
    let mut accessory = liberty_4_nc();
    let unnamed = [1, 0x50, 7, 0, 1, 1, 3];
    push(&mut accessory, command::SOUND_MODES_CHANGED, &unnamed);
    assert_eq!(
        set(&accessory, "vocal_mode", &json!(true)),
        Err(Refused::NotReported("vocal_mode"))
    );
}

#[test]
fn a_control_the_model_lacks_is_refused() {
    let lacking = [
        (liberty_4_nc(), "anc_scene"),
        (liberty_4_nc(), "eq"),
        (life_q30(), "anc_level"),
        (life_q30(), "touch_tone"),
        (life_p3(), "noise"),
    ];
    for (accessory, word) in lacking {
        assert_eq!(
            set(&accessory, word, &json!(true)),
            Err(Refused::NotOnThisModel(word))
        );
    }
}

#[test]
fn nothing_is_set_before_the_state_is_heard() {
    let accessory = connected("", LIBERTY_4_NC_SERVICE);
    assert_eq!(
        set(&accessory, "noise", &json!("anc")),
        Err(Refused::NotReady)
    );
}

#[test]
fn a_state_too_short_to_read_leaves_every_control_unreported() {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    push(&mut accessory, command::STATE, &[]);
    assert_eq!(accessory.view()["link"], "ready");
    assert_eq!(
        set(&accessory, "noise", &json!("anc")),
        Err(Refused::NotReported("noise"))
    );
}

#[test]
fn a_flag_the_state_did_not_report_is_neither_shown_nor_set() {
    let state = patched(LIBERTY_4_NC_STATE, NC_TOUCH_TONE_AT, 0xff);
    let accessory = ready("", LIBERTY_4_NC_SERVICE, &state);
    assert_eq!(accessory.view()["switches"].get("touch_tone"), None);
    assert_eq!(
        set(&accessory, "touch_tone", &json!(true)),
        Err(Refused::NotReported("touch_tone"))
    );
}
