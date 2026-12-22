use super::*;
use crate::captures::AUTO_PAUSE_SET_ACCEPTED;
use crate::captures::DOUBLE_TAP_SET_ACCEPTED;
use crate::captures::NOISE_AWARENESS_VOICE_BOOST;
use crate::captures::NOISE_OFF;
use crate::captures::NOISE_SET_ACCEPTED;
use crate::request::NoiseMode;

const DOUBLE_TAP_LEFT: Control = Control::Gesture(Gesture::DoubleTap, Side::Left);
const DOUBLE_TAP_RIGHT: Control = Control::Gesture(Gesture::DoubleTap, Side::Right);
const AUTO_PAUSE: Control = Control::Switch(Switch::AutoPause);
const LOW_LATENCY: Control = Control::Switch(Switch::LowLatency);

const NOT_WORN: &str = "Put the earbuds in first";

fn refusal(control: &str) -> Value {
    json!({"control": control})
}

#[test]
fn a_set_holds_the_asked_value_at_once() {
    let mut buds = answered_all(FREEBUDS_5I);
    let request = set(&mut buds, Control::AncLevel, &json!("cozy"));
    let setting = Setting::Noise {
        mode: NoiseMode::Anc,
        level: Some(1),
    };
    assert_eq!(request, Request::Set(setting));
    assert_eq!(chosen(&buds, "anc_level", 0), "cozy");
    set(&mut buds, Control::Noise, &json!("awareness"));
    assert_eq!(buds.view()["noise"]["chosen"], "awareness");
}

#[test]
fn a_done_answer_keeps_the_value_and_owes_the_read_back() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::Noise, &json!("off"));
    hear(&mut buds, NOISE_SET_ACCEPTED);
    assert_eq!(buds.view()["noise"]["chosen"], "off");
    assert_eq!(buds.view()["refused"], Value::Null);
    assert_eq!(buds.to_ask(), [Request::Read(Read::Noise)]);
}

#[test]
fn a_done_switch_and_gesture_set_are_read_back() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, AUTO_PAUSE, &json!(true));
    hear(&mut buds, AUTO_PAUSE_SET_ACCEPTED);
    assert_eq!(buds.view()["switches"]["auto_pause"], true);
    assert_eq!(buds.to_ask(), [Request::Read(Read::AutoPause)]);
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, DOUBLE_TAP_LEFT, &json!("next"));
    hear(&mut buds, DOUBLE_TAP_SET_ACCEPTED);
    assert_eq!(chosen(&buds, "double_tap", 0), "next");
    assert_eq!(chosen(&buds, "double_tap", 1), "play_pause");
    let read = Read::Gesture(Gesture::DoubleTap);
    assert_eq!(buds.to_ask(), [Request::Read(read)]);
}

#[test]
fn a_noise_set_refused_because_not_worn_puts_the_old_value_back_and_says_to_wear_them() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::Noise, &json!("off"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[3])]);
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
    let not_worn = json!({"control": "noise", "message": NOT_WORN});
    assert_eq!(buds.view()["refused"], not_worn);
    assert_eq!(buds.to_ask(), [Request::Read(Read::Noise)]);
}

#[test]
fn any_other_refusal_puts_the_old_value_back_and_names_the_control_with_no_message() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::AncLevel, &json!("ultra"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[1])]);
    assert_eq!(chosen(&buds, "anc_level", 0), "dynamic");
    assert_eq!(buds.view()["refused"], refusal("anc_level"));
    set(&mut buds, DOUBLE_TAP_RIGHT, &json!("previous"));
    hear_tlvs(&mut buds, ids::DOUBLE_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(chosen(&buds, "double_tap", 1), "play_pause");
    assert_eq!(buds.view()["refused"], refusal("double_tap_right"));
    set(&mut buds, AUTO_PAUSE, &json!(true));
    hear_tlvs(&mut buds, ids::AUTO_PAUSE_WRITE, &[(0x7f, &[0, 0, 0, 1])]);
    assert_eq!(buds.view()["switches"]["auto_pause"], false);
    assert_eq!(buds.view()["refused"], refusal("auto_pause"));
}

#[test]
fn a_refusal_after_two_sets_of_one_write_is_of_the_older_set_and_undoes_that_one_alone() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, DOUBLE_TAP_LEFT, &json!("next"));
    set(&mut buds, DOUBLE_TAP_RIGHT, &json!("previous"));
    hear_tlvs(&mut buds, ids::DOUBLE_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(chosen(&buds, "double_tap", 0), "play_pause");
    assert_eq!(chosen(&buds, "double_tap", 1), "previous");
    assert_eq!(buds.view()["refused"], refusal("double_tap_left"));
    assert!(buds.to_ask().is_empty());
    hear(&mut buds, DOUBLE_TAP_SET_ACCEPTED);
    assert_eq!(chosen(&buds, "double_tap", 0), "play_pause");
    assert_eq!(chosen(&buds, "double_tap", 1), "previous");
    assert_eq!(buds.view()["refused"], refusal("double_tap_left"));
    let read = Read::Gesture(Gesture::DoubleTap);
    assert_eq!(buds.to_ask(), [Request::Read(read)]);
}

#[test]
fn the_second_answer_to_two_sets_of_one_write_is_of_the_newer_set() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, DOUBLE_TAP_LEFT, &json!("next"));
    set(&mut buds, DOUBLE_TAP_RIGHT, &json!("previous"));
    hear(&mut buds, DOUBLE_TAP_SET_ACCEPTED);
    assert_eq!(buds.view()["refused"], Value::Null);
    assert!(buds.to_ask().is_empty());
    hear_tlvs(&mut buds, ids::DOUBLE_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(chosen(&buds, "double_tap", 0), "next");
    assert_eq!(chosen(&buds, "double_tap", 1), "play_pause");
    assert_eq!(buds.view()["refused"], refusal("double_tap_right"));
    let read = Read::Gesture(Gesture::DoubleTap);
    assert_eq!(buds.to_ask(), [Request::Read(read)]);
}

#[test]
fn a_refused_mode_set_leaves_a_later_level_set_held_and_its_refusal_ends_where_both_began() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::Noise, &json!("awareness"));
    set(&mut buds, Control::AncLevel, &json!("cozy"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[1])]);
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
    assert_eq!(chosen(&buds, "anc_level", 0), "cozy");
    assert_eq!(buds.view()["refused"], refusal("noise"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[1])]);
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
    assert_eq!(chosen(&buds, "anc_level", 0), "dynamic");
    assert_eq!(buds.view()["refused"], refusal("anc_level"));
    assert_eq!(buds.to_ask(), [Request::Read(Read::Noise)]);
}

#[test]
fn an_answer_with_no_set_waiting_for_it_changes_nothing() {
    let mut buds = answered_all(FREEBUDS_5I);
    let before = buds.view();
    hear_tlvs(&mut buds, ids::DOUBLE_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(buds.view(), before);
    assert!(buds.to_ask().is_empty());
}

#[test]
fn the_next_set_clears_the_refusal() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::Noise, &json!("off"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[3])]);
    set(&mut buds, LOW_LATENCY, &json!(true));
    assert_eq!(buds.view()["refused"], Value::Null);
}

#[test]
fn a_noise_push_replaces_the_value() {
    let mut buds = answered_all(SE_4_ANC);
    hear(&mut buds, NOISE_OFF);
    assert_eq!(buds.view()["noise"]["chosen"], "off");
    assert_eq!(chosen(&buds, "anc_level", 0), "dynamic");
    hear(&mut buds, NOISE_AWARENESS_VOICE_BOOST);
    assert_eq!(buds.view()["noise"]["chosen"], "awareness");
    assert_eq!(chosen(&buds, "awareness_level", 0), "voice_boost");
}

#[test]
fn a_set_before_the_earbuds_are_ready_is_refused() {
    let buds = Earbuds::of_product(FREEBUDS_5I);
    let refused = buds.set_request(Control::Noise, &json!("off"));
    assert_eq!(refused, Err(Refused::NotReady));
}

#[test]
fn a_set_on_earbuds_without_the_serial_port_service_is_refused() {
    let mut buds = Earbuds::of_product(FREEBUDS_5I);
    buds.services_read(&[]);
    let refused = buds.set_request(Control::Noise, &json!("off"));
    assert_eq!(refused, Err(Refused::UnsupportedModel));
}

#[tokio::test(start_paused = true)]
async fn a_set_in_the_quiet_time_of_the_freelace_pro_is_refused_as_not_ready() {
    let mut buds = Earbuds::of_product(FREELACE_PRO);
    buds.services_read(&[SERIAL_PORT_SERVICE.to_string()]);
    buds.followed(Instant::now());
    hear(&mut buds, BATTERY_SE_4);
    let refused = buds.set_request(Control::Noise, &json!("off"));
    assert_eq!(refused, Err(Refused::NotReady));
    let quiet_ends = buds.wake_at().expect("the end of the quiet time");
    buds.woke(quiet_ends);
    let refused = buds.set_request(Control::Noise, &json!("off"));
    assert_eq!(refused, Err(Refused::NotOnThisModel("noise")));
}

#[test]
fn a_control_the_model_lacks_is_refused() {
    let se = answered_all(SE_4_ANC);
    let swipe = Control::Gesture(Gesture::Swipe, Side::Both);
    let lacking = [
        (swipe, "swipe"),
        (AUTO_PAUSE, "auto_pause"),
        (Control::Equalizer, "eq"),
    ];
    let studio = ready(STUDIO);
    for (control, word) in lacking {
        let refused = studio.set_request(control, &json!("off"));
        assert_eq!(refused, Err(Refused::NotOnThisModel(word)));
    }
    for &(control, word) in &lacking[..2] {
        let refused = se.set_request(control, &json!("off"));
        assert_eq!(refused, Err(Refused::NotOnThisModel(word)));
    }
    let refused = studio.set_request(Control::Noise, &json!("off"));
    assert_eq!(refused, Err(Refused::NotOnThisModel("noise")));
}

#[test]
fn a_control_the_earbuds_have_not_reported_is_refused() {
    let buds = ready(FREEBUDS_5I);
    let unreported = [
        (Control::Noise, "noise"),
        (Control::AncLevel, "anc_level"),
        (Control::Equalizer, "eq"),
        (DOUBLE_TAP_LEFT, "double_tap_left"),
        (LOW_LATENCY, "low_latency"),
    ];
    for (control, word) in unreported {
        let refused = buds.set_request(control, &json!("off"));
        assert_eq!(refused, Err(Refused::NotReported(word)));
    }
}

#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let buds = answered_all(FREEBUDS_5I);
    let wrong = [
        (Control::Noise, json!("loud")),
        (Control::AncLevel, json!(1)),
        (LOW_LATENCY, json!("yes")),
    ];
    for (control, value) in wrong {
        let refused = buds.set_request(control, &value);
        assert!(
            matches!(refused, Err(Refused::BadValue { .. })),
            "{control:?}"
        );
    }
}

#[test]
fn a_gesture_action_the_device_did_not_offer_is_refused() {
    let buds = answered_all(FREEBUDS_5I);
    let refused = buds.set_request(DOUBLE_TAP_LEFT, &json!("off"));
    let takes = "one of play_pause, next, previous, assistant".to_string();
    let bad = Refused::BadValue {
        control: "double_tap_left",
        takes,
    };
    assert_eq!(refused, Err(bad));
}

#[test]
fn a_preset_is_taken_only_if_offered_and_an_unnamed_one_by_its_number() {
    let mut buds = ready(FREEBUDS_5I);
    hear_tlvs(&mut buds, ids::EQUALIZER_READ, &[(2, &[1]), (3, &[1, 20])]);
    let refused = buds.set_request(Control::Equalizer, &json!("voices"));
    assert!(matches!(refused, Err(Refused::BadValue { .. })));
    let request = buds.set_request(Control::Equalizer, &json!("preset_20"));
    assert_eq!(request, Ok(Request::Set(Setting::Equalizer(20))));
}
