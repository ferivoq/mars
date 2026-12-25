use super::*;
use crate::captures::AUTO_PAUSE_OFF;
use crate::captures::AUTO_PAUSE_SET_ACCEPTED;
use crate::captures::BATTERY_PUSH_SE_4;
use crate::captures::BATTERY_SE_4;
use crate::captures::DOUBLE_TAP_IN_CALL_ACCEPTED;
use crate::captures::DOUBLE_TAP_SE_4;
use crate::captures::DOUBLE_TAP_SET_ACCEPTED;
use crate::captures::DOUBLE_TAP_WITH_CALLS_OFF;
use crate::captures::EMPTY_DEVICE_MANAGEMENT_REPLY;
use crate::captures::EMPTY_ON_OPEN;
use crate::captures::EQUALIZER_SE_4;
use crate::captures::FEATURE_SWITCH_PUSH;
use crate::captures::LID_CLOSED;
use crate::captures::LID_OPENED;
use crate::captures::LONG_TAP_SE_4;
use crate::captures::LONG_TAP_SET_ACCEPTED;
use crate::captures::LOW_LATENCY_OFF;
use crate::captures::LOW_LATENCY_ON;
use crate::captures::LOW_LATENCY_SET_ACCEPTED;
use crate::captures::NOISE_ANC_COMFORT;
use crate::captures::NOISE_ANC_DYNAMIC;
use crate::captures::NOISE_ANC_ULTRA;
use crate::captures::NOISE_AWARENESS_NORMAL;
use crate::captures::NOISE_AWARENESS_VOICE_BOOST;
use crate::captures::NOISE_CYCLE_SE_4;
use crate::captures::NOISE_CYCLE_SET_ACCEPTED;
use crate::captures::NOISE_OFF;
use crate::captures::NOISE_SET_ACCEPTED;
use crate::captures::PRESET_ACCEPTED;
use crate::captures::PROPERTY_WRITE_ACCEPTED;
use crate::captures::SOUND_QUALITY_CONNECTIVITY;
use crate::captures::SOUND_QUALITY_SET_ACCEPTED;
use crate::captures::SWIPE_SET_ACCEPTED;
use crate::captures::SWIPE_VOLUME;
use crate::captures::TRIPLE_TAP_SE_4;
use crate::captures::TRIPLE_TAP_SET_ACCEPTED;
use crate::captures::UNKNOWN_PUSH;
use crate::captures::WEAR_BOTH_IN;
use crate::captures::WEAR_BOTH_OUT;
use crate::captures::WEAR_RIGHT_OUT;
use crate::frame;

fn heard_in(bytes: &[u8]) -> Option<Heard> {
    let whole = frame::the_only_frame_in(bytes).expect("a whole frame");
    Heard::in_frame(&whole, false)
}

fn heard_of(id: Id, tlvs: &[(u8, &[u8])]) -> Option<Heard> {
    heard_in(&frame::encoded(id, tlvs).expect("a frame"))
}

fn answered(write: Id, outcome: Outcome) -> Heard {
    Heard::Answered { write, outcome }
}

fn gesture(gesture: Gesture, left: u8, right: Option<u8>, offered: &[u8]) -> Heard {
    Heard::Gesture {
        gesture,
        left: Some(left),
        right,
        offered: offered.to_vec(),
    }
}

#[test]
fn a_battery_reply_and_a_battery_push_both_give_the_battery() {
    for capture in [BATTERY_SE_4, BATTERY_PUSH_SE_4] {
        assert!(
            matches!(heard_in(capture), Some(Heard::Battery(_))),
            "{capture:02x?}"
        );
    }
}

#[test]
fn a_noise_state_is_read_level_first_then_mode() {
    let states = [
        (NOISE_ANC_DYNAMIC, 1, 3),
        (NOISE_ANC_COMFORT, 1, 1),
        (NOISE_ANC_ULTRA, 1, 2),
        (NOISE_AWARENESS_NORMAL, 2, 2),
        (NOISE_AWARENESS_VOICE_BOOST, 2, 1),
        (NOISE_OFF, 0, 0),
    ];
    for (capture, mode, level) in states {
        let noise = Some(Heard::Noise { mode, level });
        assert_eq!(heard_in(capture), noise, "{capture:02x?}");
    }
}

#[test]
fn a_model_with_one_battery_hears_the_overall_figure_alone() {
    let whole = frame::the_only_frame_in(BATTERY_SE_4).expect("a whole frame");
    let Some(Heard::Battery(battery)) = Heard::in_frame(&whole, true) else {
        panic!("a battery");
    };
    assert_eq!((battery.single, battery.left), (Some(100), None));
}

#[test]
fn a_state_push_with_a_noise_mode_in_tag_1_says_it_changed_and_wear_says_nothing() {
    for mode in 0..=2 {
        let changed = heard_of(ids::STATE_CHANGED, &[(1, &[mode])]);
        assert_eq!(changed, Some(Heard::NoiseModeChanged), "{mode}");
    }
    assert_eq!(heard_of(ids::STATE_CHANGED, &[(8, &[1]), (9, &[0])]), None);
}

#[test]
fn a_state_push_whose_tag_1_is_no_noise_mode_says_nothing() {
    let not_a_mode: [&[u8]; 5] = [&[], &[3], &[0xff], &[1, 0], &[0, 1, 2]];
    for value in not_a_mode {
        let heard = heard_of(ids::STATE_CHANGED, &[(1, value)]);
        assert_eq!(heard, None, "{value:?}");
    }
    let with_wear = heard_of(ids::STATE_CHANGED, &[(1, &[7]), (8, &[1]), (9, &[1])]);
    assert_eq!(with_wear, None);
}

#[test]
fn a_gesture_reply_gives_each_side_and_the_codes_the_device_offers() {
    let cycles = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let replies = [
        (
            DOUBLE_TAP_SE_4,
            Some(gesture(Gesture::DoubleTap, 1, Some(1), &[0, 1, 2, 7])),
        ),
        (
            DOUBLE_TAP_WITH_CALLS_OFF,
            Some(gesture(Gesture::DoubleTap, 1, Some(2), &[1, 7, 2, 0, 0xff])),
        ),
        (
            TRIPLE_TAP_SE_4,
            Some(gesture(Gesture::TripleTap, 7, Some(2), &[2, 7, 0xff])),
        ),
        (
            LONG_TAP_SE_4,
            Some(gesture(
                Gesture::LongTap,
                10,
                Some(10),
                &[0, 10, 18, 19, 0xff],
            )),
        ),
        (
            NOISE_CYCLE_SE_4,
            Some(gesture(Gesture::NoiseCycle, 3, Some(3), &cycles)),
        ),
        (
            SWIPE_VOLUME,
            Some(gesture(Gesture::Swipe, 0, None, &[0, 0xff])),
        ),
    ];
    for (capture, reply) in replies {
        assert_eq!(heard_in(capture), reply, "{capture:02x?}");
    }
}

#[test]
fn the_equalizer_reply_gives_the_held_preset_and_the_offered_ones() {
    let equalizer = Heard::Equalizer {
        held: Some(1),
        offered: vec![1, 2, 3, 9],
    };
    assert_eq!(heard_in(EQUALIZER_SE_4), Some(equalizer));
}

#[test]
fn each_switch_reply_gives_its_switch() {
    let replies = [
        (LOW_LATENCY_OFF, Switch::LowLatency, false),
        (LOW_LATENCY_ON, Switch::LowLatency, true),
        (SOUND_QUALITY_CONNECTIVITY, Switch::SoundQuality, false),
        (AUTO_PAUSE_OFF, Switch::AutoPause, false),
    ];
    for (capture, switch, on) in replies {
        assert_eq!(
            heard_in(capture),
            Some(Heard::Switch(switch, on)),
            "{capture:02x?}"
        );
    }
    assert_eq!(heard_of(ids::LOW_LATENCY, &[(2, &[2])]), None);
}

#[test]
fn every_captured_write_answer_says_done() {
    let answers = [
        (NOISE_SET_ACCEPTED, ids::NOISE_WRITE),
        (PRESET_ACCEPTED, ids::EQUALIZER_WRITE),
        (LOW_LATENCY_SET_ACCEPTED, ids::LOW_LATENCY),
        (SOUND_QUALITY_SET_ACCEPTED, ids::SOUND_QUALITY_WRITE),
        (AUTO_PAUSE_SET_ACCEPTED, ids::AUTO_PAUSE_WRITE),
        (DOUBLE_TAP_SET_ACCEPTED, ids::DOUBLE_TAP_WRITE),
        (DOUBLE_TAP_IN_CALL_ACCEPTED, ids::DOUBLE_TAP_WRITE),
        (TRIPLE_TAP_SET_ACCEPTED, ids::TRIPLE_TAP_WRITE),
        (LONG_TAP_SET_ACCEPTED, ids::LONG_TAP_WRITE),
        (NOISE_CYCLE_SET_ACCEPTED, ids::NOISE_CYCLE_WRITE),
        (SWIPE_SET_ACCEPTED, ids::SWIPE_WRITE),
        (PROPERTY_WRITE_ACCEPTED, Id::new(0x01, 0x39)),
    ];
    for (capture, write) in answers {
        assert_eq!(
            heard_in(capture),
            Some(answered(write, Outcome::Done)),
            "{capture:02x?}"
        );
    }
}

#[test]
fn a_noise_answer_of_3_means_not_worn_and_any_other_status_a_refusal() {
    let not_worn = heard_of(ids::NOISE_WRITE, &[(2, &[3])]);
    assert_eq!(not_worn, Some(answered(ids::NOISE_WRITE, Outcome::NotWorn)));
    let refused = heard_of(ids::NOISE_WRITE, &[(2, &[1])]);
    assert_eq!(refused, Some(answered(ids::NOISE_WRITE, Outcome::Refused)));
}

#[test]
fn a_result_other_than_100000_is_a_refusal() {
    let done = heard_of(ids::AUTO_PAUSE_WRITE, &[(0x7f, &[0x00, 0x01, 0x86, 0xa0])]);
    assert_eq!(done, Some(answered(ids::AUTO_PAUSE_WRITE, Outcome::Done)));
    let refused = heard_of(ids::AUTO_PAUSE_WRITE, &[(0x7f, &[0x00, 0x01, 0x86, 0xa1])]);
    assert_eq!(
        refused,
        Some(answered(ids::AUTO_PAUSE_WRITE, Outcome::Refused))
    );
}

#[test]
fn a_gesture_answer_of_2_in_tag_3_is_a_refusal() {
    let refused = heard_of(ids::NOISE_CYCLE_WRITE, &[(3, &[2])]);
    assert_eq!(
        refused,
        Some(answered(ids::NOISE_CYCLE_WRITE, Outcome::Refused))
    );
}

#[test]
fn pushes_and_replies_the_extension_does_not_use_say_nothing() {
    let unused = [
        EMPTY_ON_OPEN,
        LID_CLOSED,
        LID_OPENED,
        FEATURE_SWITCH_PUSH,
        UNKNOWN_PUSH,
        EMPTY_DEVICE_MANAGEMENT_REPLY,
        WEAR_BOTH_OUT,
        WEAR_BOTH_IN,
        WEAR_RIGHT_OUT,
    ];
    for capture in unused {
        assert_eq!(heard_in(capture), None, "{capture:02x?}");
    }
}
