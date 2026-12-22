use mars_ext_accessory::SERIAL_PORT_SERVICE;

use super::*;
use crate::equalizer::Preset;
use crate::frame::Frames;

fn features(service: &str, product: &str) -> Features {
    Features::known(&[service.to_string()], product).unwrap()
}

fn liberty_4_nc() -> Features {
    features("0cf12d31-fac3-4553-bd80-d6832e7b3947", "")
}

fn pair_without_case() -> Features {
    features("0cf12d31-fac3-4553-bd80-d6832e7b3949", "")
}

fn life_q30() -> Features {
    features(SERIAL_PORT_SERVICE, "anker-soundcore-life-q30")
}

fn heard(bytes: &[u8], features: &Features) -> Option<Heard> {
    let mut frames = Frames::default();
    frames.received(bytes);
    Heard::in_frame(&frames.next().unwrap(), features)
}

#[test]
fn a_sound_modes_push_is_read_in_the_models_layout() {
    let push = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x06, 0x01, 0x0e, 0x00, 0x00, 0x01, 0x01, 0x00, 0x20,
    ];
    let Some(Heard::SoundModes(modes)) = heard(&push, &life_q30()) else {
        panic!("sound modes expected");
    };
    assert_eq!(modes.body(), [0x00, 0x01, 0x01, 0x00]);
    assert_eq!(modes.scene(), Some(1));
    assert_eq!(heard(&push, &liberty_4_nc()), None);
    assert_eq!(heard(&push, &pair_without_case()), None);
}

#[test]
fn a_pair_level_push_is_read_with_a_case_only_on_a_model_with_one() {
    let two = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x03, 0x0c, 0x00, 0x03, 0x04, 0x20,
    ];
    let without = Heard::PairLevels {
        left: 3,
        right: 4,
        case: None,
    };
    assert_eq!(heard(&two, &liberty_4_nc()), Some(without));
    let four = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x03, 0x0e, 0x00, 0x04, 0x05, 0x01, 0x02, 0x27,
    ];
    let with = Heard::PairLevels {
        left: 4,
        right: 5,
        case: Some(1),
    };
    assert_eq!(heard(&four, &liberty_4_nc()), Some(with));
    let dropped = Heard::PairLevels {
        left: 4,
        right: 5,
        case: None,
    };
    assert_eq!(heard(&four, &pair_without_case()), Some(dropped));
}

#[test]
fn a_level_push_of_the_other_shape_is_ignored() {
    let single = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x03, 0x0b, 0x00, 0x02, 0x1a,
    ];
    assert_eq!(heard(&single, &life_q30()), Some(Heard::Level(2)));
    assert_eq!(heard(&single, &liberty_4_nc()), None);
    let pair = frame::from_device(command::BATTERY_LEVEL, &[3, 4]);
    assert_eq!(heard(&pair, &life_q30()), None);
}

#[test]
fn a_charging_push_is_read_in_the_shape_of_the_model() {
    let pair = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x04, 0x0c, 0x00, 0x01, 0x00, 0x1b,
    ];
    let single = [
        0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x04, 0x0b, 0x00, 0x01, 0x1a,
    ];
    let charging = Heard::PairCharging {
        left: true,
        right: false,
    };
    assert_eq!(heard(&pair, &liberty_4_nc()), Some(charging));
    assert_eq!(heard(&single, &life_q30()), Some(Heard::Charging(true)));
    assert_eq!(heard(&pair, &life_q30()), None);
    assert_eq!(heard(&single, &liberty_4_nc()), None);
}

#[test]
fn a_tws_push_is_heard_on_pairs_only() {
    let push = frame::from_device(command::TWS_STATUS, &[0, 1]);
    let tws = Tws {
        host_is_right: false,
        both_connected: true,
    };
    assert_eq!(heard(&push, &liberty_4_nc()), Some(Heard::Tws(tws)));
    assert_eq!(heard(&push, &life_q30()), None);
}

#[test]
fn a_sound_modes_push_shorter_than_the_models_body_is_ignored() {
    let short = frame::from_device(command::SOUND_MODES_CHANGED, &[0, 1, 1]);
    assert_eq!(heard(&short, &life_q30()), None);
}

#[test]
fn an_acknowledgement_is_ignored() {
    let ack = frame::from_device(command::SET_SOUND_MODES, &[]);
    assert_eq!(heard(&ack, &liberty_4_nc()), None);
}

#[test]
fn a_state_that_does_not_fit_the_layout_is_still_heard_as_the_state() {
    let state = frame::from_device(command::STATE, &[0; 200]);
    assert_eq!(
        heard(&state, &pair_without_case()),
        Some(Heard::State(None))
    );
}

#[test]
fn every_request_is_framed_as_recorded() {
    let frames: [(Request, &[u8]); 5] = [
        (
            Request::AskState,
            &[0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x01, 0x0a, 0x00, 0x02],
        ),
        (
            Request::SetFlag(Flag::WearDetection, true),
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x81, 0x0b, 0x00, 0x01, 0x84,
            ],
        ),
        (
            Request::SetFlag(Flag::WearingTone, true),
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x8c, 0x0b, 0x00, 0x01, 0x8f,
            ],
        ),
        (
            Request::SetFlag(Flag::TouchTone, true),
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x83, 0x0b, 0x00, 0x01, 0x86,
            ],
        ),
        (
            Request::SetFlag(Flag::TouchTone, false),
            &[
                0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x83, 0x0b, 0x00, 0x00, 0x85,
            ],
        ),
    ];
    for (request, frame) in frames {
        assert_eq!(request.frame().unwrap(), frame, "{request:?}");
    }
}

#[test]
fn every_preset_makes_a_frame_that_may_be_sent() {
    for key in crate::equalizer::keys() {
        let request = Request::SetEqualizer(Preset::by_key(key).unwrap());
        let frame = request.frame().unwrap();
        assert!(!forbidden::frame_never_sent(&frame), "{key}");
    }
}
