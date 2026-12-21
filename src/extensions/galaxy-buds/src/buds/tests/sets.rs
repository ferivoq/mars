use serde_json::json;
use tokio::time::Instant;

use super::*;
use crate::choices::EqPreset;
use crate::choices::NoiseMode;
use crate::settings::Sides;
use crate::switch::Flag;

const ACKNOWLEDGED: u8 = 0x42;
const NOISE_CHANGED: u8 = 0x77;
const RING_STOP: u8 = 0xa1;
const EQUALIZER_AT: usize = 9;
const TOUCH_HOLD_AT: usize = 11;
const NOISE_AT: usize = 12;
const VOICE_DETECT: Control = Control::Switch(Switch::Flag(Flag::VoiceDetect));
const SIREN_DETECT: Control = Control::Switch(Switch::Flag(Flag::SirenDetect));
const IN_EAR_CALLS: Control = Control::Switch(Switch::Flag(Flag::InEarCalls));

fn acknowledgement(payload: &[u8]) -> Frame {
    frame_in(&frame::encoded(ACKNOWLEDGED, payload))
}

fn hold_set(left: u8, right: u8, assistants: Option<Sides>) -> Request {
    Request::Set(Setting::TouchHold {
        actions: Sides { left, right },
        assistants,
    })
}

fn frame_bytes(request: Request) -> usize {
    let frame = request.frame().expect("a request that may be sent");
    frame.len()
}

fn bad_value(control: &'static str, takes: &str) -> Refused {
    Refused::BadValue {
        control,
        takes: takes.into(),
    }
}

#[test]
fn every_control_is_found_again_by_its_word_and_no_other_word_is_one() {
    for (control, _) in every_control() {
        assert_eq!(Control::from_word(control.word()), Some(control));
    }
    for word in ["", "noise_cycle", "touch_hold", "ring", "model"] {
        assert_eq!(Control::from_word(word), None, "{word}");
    }
}

#[test]
fn a_set_that_was_sent_holds_the_value_asked() {
    let mut buds = ready(BUDS4_PRO);
    let sets = [
        (Control::Noise, json!("adaptive")),
        (Control::AmbientLevel, json!(4)),
        (Control::AncLevel, json!(1)),
        (Control::Balance, json!(20)),
        (Control::Equalizer, json!("bass_boost")),
        (Control::TouchHold(Side::Left), json!("voice_assistant")),
        (Control::NoiseCycle(Side::Right), json!(["ambient", "off"])),
        (VOICE_DETECT, json!(true)),
        (IN_EAR_CALLS, json!(false)),
        (Control::Switch(Switch::DeclineCalls), json!(false)),
    ];
    for (control, value) in sets {
        set(&mut buds, control, &value);
    }
    let view = buds.view();
    assert_eq!(view["noise"]["chosen"], "adaptive");
    assert_eq!(view["ambient_level"]["value"], 4);
    assert_eq!(view["anc_level"]["value"], 1);
    assert_eq!(view["balance"]["value"], 20);
    assert_eq!(view["eq"]["chosen"], "bass_boost");
    assert_eq!(view["touch_hold"]["left"]["chosen"], "voice_assistant");
    assert_eq!(view["touch_hold"]["right"]["chosen"], "noise");
    assert_eq!(view["noise_cycle"]["left"], json!(["anc", "ambient"]));
    assert_eq!(view["noise_cycle"]["right"], json!(["off", "ambient"]));
    let switches = &view["switches"];
    assert_eq!(switches["voice_detect"], true);
    assert_eq!(switches["in_ear_calls"], false);
    assert_eq!(switches["decline_calls"], false);
    assert_eq!(switches["answer_calls"], true);
}

#[test]
fn a_control_can_be_set_again_right_after_a_set_of_it_was_sent() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::Noise, &json!("ambient"));
    let again = set(&mut buds, Control::Noise, &json!("off"));
    assert_eq!(again, Request::Set(Setting::Noise(NoiseMode::Off)));
    assert_eq!(buds.view()["noise"]["chosen"], "off");
}

#[test]
fn a_noise_change_from_the_buds_overrides_the_mode_a_set_holds() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::Noise, &json!("adaptive"));
    assert_eq!(buds.view()["noise"]["chosen"], "adaptive");
    let ambient = frame::encoded(NOISE_CHANGED, &[NoiseMode::Ambient.wire()]);
    buds.received(&frame_in(&ambient));
    assert_eq!(buds.view()["noise"]["chosen"], "ambient");
}

#[test]
fn an_extended_status_from_the_buds_overrides_what_the_sets_hold() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::Noise, &json!("adaptive"));
    set(&mut buds, Control::Equalizer, &json!("soft"));
    buds.received(&extended_status_with(NOISE_AT, NoiseMode::Off.wire()));
    let view = buds.view();
    assert_eq!(view["noise"]["chosen"], "off");
    assert_eq!(view["eq"]["chosen"], "normal");
    buds.received(&extended_status_with(
        EQUALIZER_AT,
        EqPreset::Dynamic.wire(),
    ));
    assert_eq!(buds.view()["eq"]["chosen"], "dynamic");
}

#[test]
fn an_acknowledgement_holds_the_value_the_buds_report_for_the_setting() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::AmbientLevel, &json!(4));
    set(&mut buds, VOICE_DETECT, &json!(true));
    for payload in [[0x84, 3], [0x7a, 0], [0x6e, 1]] {
        buds.received(&acknowledgement(&payload));
    }
    let view = buds.view();
    assert_eq!(view["ambient_level"]["value"], 3);
    assert_eq!(view["switches"]["voice_detect"], false);
    assert_eq!(view["switches"]["in_ear_calls"], false);
    assert_eq!(view["link"], "ready");
}

#[test]
fn an_acknowledgement_of_a_noise_set_changes_nothing() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::Noise, &json!("adaptive"));
    buds.received(&acknowledgement(&[0x78, 0]));
    assert_eq!(buds.view()["noise"]["chosen"], "adaptive");
}

#[test]
fn an_acknowledgement_before_the_first_status_is_dropped() {
    let mut buds = connecting(BUDS4_PRO);
    let before = buds.view();
    buds.received(&acknowledgement(&[0x84, 3]));
    assert_eq!(buds.view(), before);
}

#[test]
fn a_side_set_keeps_what_the_other_side_was_just_set_to() {
    let no_assistant = Some(Sides { left: 0, right: 0 });
    let mut buds = ready(BUDS4_PRO);
    let left = Control::TouchHold(Side::Left);
    let right = Control::TouchHold(Side::Right);
    let sent = set(&mut buds, left, &json!("voice_assistant"));
    assert_eq!(sent, hold_set(1, 2, no_assistant));
    let sent = set(&mut buds, right, &json!("voice_assistant"));
    assert_eq!(sent, hold_set(1, 1, no_assistant));
    let sent = set(&mut buds, left, &json!("noise"));
    assert_eq!(sent, hold_set(2, 1, no_assistant));
    let view = buds.view();
    assert_eq!(view["touch_hold"]["left"]["chosen"], "noise");
    assert_eq!(view["touch_hold"]["right"]["chosen"], "voice_assistant");
}

#[test]
fn the_buds4_models_set_touch_and_hold_with_four_bytes_and_the_older_ones_with_two() {
    let left = Control::TouchHold(Side::Left);
    let asked = json!("voice_assistant");
    for model in [BUDS2, BUDS2_PRO, BUDS3_PRO] {
        let two = ready(model).set_request(left, &asked);
        assert_eq!(two, Ok(hold_set(1, 2, None)));
        assert_eq!(two.map(frame_bytes), Ok(9));
    }
    for model in [BUDS4, BUDS4_PRO] {
        let four = ready(model).set_request(left, &asked);
        assert_eq!(four, Ok(hold_set(1, 2, Some(Sides::both(0)))));
        assert_eq!(four.map(frame_bytes), Ok(11));
    }
}

#[test]
fn the_other_side_keeps_an_action_the_program_has_no_key_for() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_with(TOUCH_HOLD_AT, 0x52));
    let right = Control::TouchHold(Side::Right);
    assert_eq!(
        buds.set_request(right, &json!("voice_assistant")),
        Ok(hold_set(5, 1, Some(Sides { left: 0, right: 0 })))
    );
}

#[test]
fn a_cycle_set_keeps_the_other_sides_modes_and_takes_two_or_more() {
    let mut buds = ready(BUDS4_PRO);
    let left = Control::NoiseCycle(Side::Left);
    let sent = set(&mut buds, left, &json!(["adaptive", "anc", "off"]));
    assert_eq!(
        sent,
        Request::Set(Setting::NoiseCycle(Sides {
            left: 0xe,
            right: 0xa,
        }))
    );
    let takes = "2 or more of off, anc, ambient, adaptive";
    let refused = [
        json!(["anc"]),
        json!(["anc", "anc"]),
        json!([]),
        json!(["anc", "other"]),
        json!(["anc", 2]),
        json!("anc"),
        json!(null),
    ];
    for value in refused {
        assert_eq!(
            buds.set_request(left, &value),
            Err(bad_value("noise_cycle_left", takes)),
            "{value}"
        );
    }
    assert_eq!(
        buds.view()["noise_cycle"]["left"],
        json!(["off", "anc", "adaptive"])
    );
}

#[test]
fn ringing_shows_once_sent_and_ends_when_stopped_here_or_on_the_buds() {
    let mut buds = ready(BUDS4_PRO);
    assert_eq!(buds.ring_request(true), Ok(Request::RingStart));
    assert_eq!(buds.view()["ringing"], false);
    buds.sent(Request::RingStart);
    assert_eq!(buds.view()["ringing"], true);
    buds.received(&frame_in(&frame::encoded(RING_STOP, &[])));
    assert_eq!(buds.view()["ringing"], false);
    buds.sent(Request::RingStart);
    assert_eq!(buds.ring_request(false), Ok(Request::RingStop));
    buds.sent(Request::RingStop);
    assert_eq!(buds.view()["ringing"], false);
}

#[test]
fn nothing_is_asked_of_buds_that_are_not_ready() {
    let mut buds = connecting(BUDS4_PRO);
    assert_eq!(
        buds.set_request(Control::Noise, &json!("off")),
        Err(Refused::NotReady)
    );
    assert_eq!(buds.ring_request(true), Err(Refused::NotReady));
    buds.link_lost(Instant::now());
    assert_eq!(buds.ring_request(true), Err(Refused::NotReady));
}

#[test]
fn a_value_a_control_does_not_take_is_refused() {
    let buds = ready(BUDS4_PRO);
    let refused = [
        (Control::AmbientLevel, json!(5), "a level from 0 to 4"),
        (Control::AmbientLevel, json!(-1), "a level from 0 to 4"),
        (Control::AmbientLevel, json!("2"), "a level from 0 to 4"),
        (Control::AmbientLevel, json!(1.5), "a level from 0 to 4"),
        (Control::AncLevel, json!(5), "a level from 0 to 4"),
        (Control::Balance, json!(33), "a level from 0 to 32"),
        (Control::Balance, json!(256), "a level from 0 to 32"),
        (VOICE_DETECT, json!(1), "true or false"),
        (SIREN_DETECT, json!("on"), "true or false"),
        (
            Control::Equalizer,
            json!("other"),
            "one of normal, bass_boost, soft, dynamic, clear, treble_boost",
        ),
    ];
    for (control, value, takes) in refused {
        assert_eq!(
            buds.set_request(control, &value),
            Err(bad_value(control.word(), takes)),
            "{value}"
        );
    }
    assert!(buds.set_request(Control::Balance, &json!(0)).is_ok());
    assert!(buds.set_request(Control::Balance, &json!(32)).is_ok());
    assert!(buds.set_request(Control::AncLevel, &json!(0)).is_ok());
}

#[test]
fn the_models_from_buds3_pro_on_do_not_hold_for_volume_or_spotify() {
    for model in [BUDS3_PRO, BUDS4, BUDS4_PRO] {
        let buds = ready(model);
        for value in ["volume", "spotify", "other"] {
            assert_eq!(
                buds.set_request(Control::TouchHold(Side::Left), &json!(value)),
                Err(bad_value(
                    "touch_hold_left",
                    "one of voice_assistant, noise"
                )),
                "{value}"
            );
        }
    }
}

#[test]
fn a_control_the_status_did_not_report_cannot_be_set() {
    let mut buds = connecting(BUDS4_PRO);
    buds.received(&extended_status_of(24));
    let unreported = [
        (Control::AncLevel, json!(2)),
        (Control::Balance, json!(16)),
        (SIREN_DETECT, json!(true)),
        (IN_EAR_CALLS, json!(false)),
    ];
    for (control, value) in unreported {
        assert_eq!(
            buds.set_request(control, &value),
            Err(Refused::NotReported(control.word()))
        );
    }
    assert!(buds.set_request(Control::AmbientLevel, &json!(2)).is_ok());
    let media_controls = Control::Switch(Switch::MediaControls);
    assert!(buds.set_request(media_controls, &json!(false)).is_ok());
}
