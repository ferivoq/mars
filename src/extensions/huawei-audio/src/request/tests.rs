use super::*;
use crate::captures::AUTO_PAUSE_READ_REQUEST;
use crate::captures::BATTERY_READ_REQUEST;
use crate::captures::EQUALIZER_READ_REQUEST;
use crate::captures::LOW_LATENCY_READ_REQUEST;
use crate::captures::NOISE_READ_REQUEST;
use crate::captures::SELECT_PRESET_DEFAULT;
use crate::captures::SET_ANC_COMFORT;
use crate::captures::SET_ANC_DYNAMIC;
use crate::captures::SET_ANC_ULTRA;
use crate::captures::SET_AUTO_PAUSE_ON;
use crate::captures::SET_AWARENESS;
use crate::captures::SET_DOUBLE_TAP_LEFT_ASSISTANT;
use crate::captures::SET_DOUBLE_TAP_LEFT_NEXT;
use crate::captures::SET_LONG_TAP_LEFT_ASSISTANT;
use crate::captures::SET_LOW_LATENCY_ON;
use crate::captures::SET_NOISE_CYCLE_LEFT_OFF_ANC;
use crate::captures::SET_SOUND_QUALITY_ON;
use crate::captures::SET_SWIPE_OFF;
use crate::captures::SET_TRIPLE_TAP_LEFT_NEXT;
use crate::captures::SET_VOICE_BOOST;
use crate::captures::SOUND_QUALITY_READ_REQUEST;

fn assert_sends(request: Request, bytes: &[u8]) {
    assert_eq!(request.frame(), Ok(bytes.to_vec()), "{request:?}");
}

fn noise(mode: NoiseMode, level: Option<u8>) -> Request {
    Request::Set(Setting::Noise { mode, level })
}

fn gesture(gesture: Gesture, side: Side, code: u8) -> Request {
    Request::Set(Setting::Gesture {
        gesture,
        side,
        code,
    })
}

#[test]
fn every_read_is_the_captured_request() {
    let reads = [
        (Read::Battery, BATTERY_READ_REQUEST),
        (Read::Noise, NOISE_READ_REQUEST),
        (Read::Equalizer, EQUALIZER_READ_REQUEST),
        (Read::LowLatency, LOW_LATENCY_READ_REQUEST),
        (Read::SoundQuality, SOUND_QUALITY_READ_REQUEST),
        (Read::AutoPause, AUTO_PAUSE_READ_REQUEST),
    ];
    for (read, bytes) in reads {
        assert_sends(Request::Read(read), bytes);
    }
}

#[test]
fn the_about_read_asks_for_tags_0_to_24() {
    let mut bytes = vec![0x5a, 0x00, 0x35, 0x00, 0x01, 0x07];
    bytes.extend((0..=0x18).flat_map(|tag| [tag, 0]));
    bytes.extend([0x1e, 0x41]);
    assert_sends(Request::Read(Read::About), &bytes);
}

#[test]
fn a_gesture_read_asks_for_both_sides() {
    for gesture in Gesture::ALL {
        let tlvs: [(u8, &[u8]); 2] = [(1, &[]), (2, &[])];
        let bytes = frame::encoded(gesture.read_id(), &tlvs).expect("a frame");
        assert_sends(Request::Read(Read::Gesture(gesture)), &bytes);
    }
}

#[test]
fn a_noise_set_writes_the_mode_then_the_level() {
    assert_sends(noise(NoiseMode::Awareness, None), SET_AWARENESS);
    assert_sends(noise(NoiseMode::Anc, Some(1)), SET_ANC_COMFORT);
    assert_sends(noise(NoiseMode::Anc, Some(3)), SET_ANC_DYNAMIC);
    assert_sends(noise(NoiseMode::Anc, Some(2)), SET_ANC_ULTRA);
    assert_sends(noise(NoiseMode::Awareness, Some(1)), SET_VOICE_BOOST);
}

#[test]
fn noise_off_writes_two_zero_bytes() {
    let off = frame::encoded(ids::NOISE_WRITE, &[(1, &[0, 0])]).expect("a frame");
    assert_sends(noise(NoiseMode::Off, None), &off);
}

#[test]
fn a_gesture_set_writes_the_tag_of_its_side() {
    let left = |which, code| gesture(which, Side::Left, code);
    assert_sends(left(Gesture::DoubleTap, 0), SET_DOUBLE_TAP_LEFT_ASSISTANT);
    assert_sends(left(Gesture::DoubleTap, 2), SET_DOUBLE_TAP_LEFT_NEXT);
    assert_sends(left(Gesture::TripleTap, 2), SET_TRIPLE_TAP_LEFT_NEXT);
    assert_sends(left(Gesture::LongTap, 0), SET_LONG_TAP_LEFT_ASSISTANT);
    assert_sends(left(Gesture::NoiseCycle, 1), SET_NOISE_CYCLE_LEFT_OFF_ANC);
    let right = frame::encoded(ids::DOUBLE_TAP_WRITE, &[(2, &[7])]).expect("a frame");
    assert_sends(gesture(Gesture::DoubleTap, Side::Right, 7), &right);
}

#[test]
fn a_swipe_set_writes_the_same_code_on_both_tags() {
    assert_sends(gesture(Gesture::Swipe, Side::Both, 0xff), SET_SWIPE_OFF);
}

#[test]
fn preset_and_switch_sets_are_the_captured_writes() {
    assert_sends(Request::Set(Setting::Equalizer(1)), SELECT_PRESET_DEFAULT);
    let switches = [
        (Switch::LowLatency, SET_LOW_LATENCY_ON),
        (Switch::SoundQuality, SET_SOUND_QUALITY_ON),
        (Switch::AutoPause, SET_AUTO_PAUSE_ON),
    ];
    for (switch, bytes) in switches {
        assert_sends(Request::Set(Setting::Switch(switch, true)), bytes);
    }
}

#[test]
fn every_set_is_read_back_and_only_low_latency_after_a_second() {
    let latency = Setting::Switch(Switch::LowLatency, false);
    assert_eq!(latency.read_back(), Read::LowLatency);
    assert_eq!(latency.settles_in(), Duration::from_secs(1));
    let pause = Setting::Switch(Switch::AutoPause, false);
    let quality = Setting::Switch(Switch::SoundQuality, true);
    let noise = Setting::Noise {
        mode: NoiseMode::Off,
        level: None,
    };
    let at_once = [
        (pause, Read::AutoPause),
        (quality, Read::SoundQuality),
        (noise, Read::Noise),
        (Setting::Equalizer(1), Read::Equalizer),
    ];
    for (setting, read) in at_once {
        assert_eq!(setting.read_back(), read);
        assert_eq!(setting.settles_in(), Duration::ZERO, "{setting:?}");
    }
}
