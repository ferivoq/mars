use super::*;
use crate::captures::BUDS4_PRO_EXTENDED_STATUS;

mod models;
mod sets;

const PAYLOAD_BYTES: usize = 62;
const HEAD_BYTES: usize = 13;
const GESTURES_AT: usize = 10;
const NOISE_CYCLE_AT: usize = 21;
const EVERY_GESTURE_BUT_DECLINE: u8 = 0xdf;
const NO_MEDIA_GESTURE: u8 = 0xb1;

const VOICE_DETECT: Switch = Switch::Flag(Flag::VoiceDetect);
const SIREN_DETECT: Switch = Switch::Flag(Flag::SirenDetect);
const NOISE_WITH_ONE_EARBUD: Switch = Switch::Flag(Flag::NoiseWithOneEarbud);
const ADJUST_SOUND_TO_FIT: Switch = Switch::Flag(Flag::AdjustSoundToFit);
const PAUSE_MEDIA: Switch = Switch::Flag(Flag::PauseMedia);
const IN_EAR_CALLS: Switch = Switch::Flag(Flag::InEarCalls);

fn payload_of(frame: &[u8]) -> Vec<u8> {
    frame[4..frame.len() - 3].to_vec()
}

fn captured() -> Vec<u8> {
    payload_of(BUDS4_PRO_EXTENDED_STATUS)
}

fn settings_of(layout: StatusLayout, payload: &[u8]) -> Settings {
    let settings = Settings::in_extended_status(payload, layout);
    settings.expect("a status long enough for the settings")
}

fn settings_in(payload: &[u8]) -> Settings {
    settings_of(StatusLayout::BUDS4_PRO, payload)
}

fn captured_with(at: usize, byte: u8) -> Settings {
    let mut payload = captured();
    payload[at] = byte;
    settings_in(&payload)
}

fn flag(flag: Flag, on: bool) -> Setting {
    Setting::Flag { flag, on }
}

#[test]
fn the_captured_62_byte_status_gives_each_value_from_its_byte() {
    assert_eq!(captured().len(), PAYLOAD_BYTES);
    let settings = settings_in(&captured());
    assert_eq!(settings.noise, Some(NoiseMode::Anc));
    assert_eq!(settings.ambient_level, Some(2));
    assert_eq!(settings.anc_level, Some(4));
    assert_eq!(settings.balance, Some(16));
    assert_eq!(settings.equalizer, Some(EqPreset::Normal));
    assert_eq!(settings.touch_hold, Sides { left: 2, right: 2 });
    assert_eq!(
        settings.noise_cycle,
        Some(Sides {
            left: NoiseMode::Anc.cycle_bit() | NoiseMode::Ambient.cycle_bit(),
            right: NoiseMode::Anc.cycle_bit() | NoiseMode::Adaptive.cycle_bit(),
        })
    );
}

#[test]
fn the_captured_status_gives_each_switch_from_its_byte() {
    let settings = settings_in(&captured());
    let switches = [
        (VOICE_DETECT, false),
        (SIREN_DETECT, false),
        (NOISE_WITH_ONE_EARBUD, false),
        (ADJUST_SOUND_TO_FIT, true),
        (PAUSE_MEDIA, false),
        (IN_EAR_CALLS, true),
        (Switch::MediaControls, true),
        (Switch::AnswerCalls, true),
        (Switch::DeclineCalls, true),
    ];
    assert_eq!(switches.len(), Switch::ALL.len());
    for (switch, on) in switches {
        assert_eq!(settings.switch(switch), Some(on), "{switch:?}");
    }
}

#[test]
fn each_switch_byte_of_the_status_changes_its_switch_and_no_other() {
    let captured_switches = settings_in(&captured());
    let bytes = [
        (26, 1, VOICE_DETECT, true),
        (28, 1, NOISE_WITH_ONE_EARBUD, true),
        (34, 1, IN_EAR_CALLS, false),
        (46, 1, PAUSE_MEDIA, true),
        (49, 0, ADJUST_SOUND_TO_FIT, false),
        (52, 1, SIREN_DETECT, true),
    ];
    for (at, byte, changed, on) in bytes {
        let settings = captured_with(at, byte);
        assert_eq!(settings.switch(changed), Some(on), "byte {at}");
        for &other in Switch::ALL {
            if other != changed {
                let kept = captured_switches.switch(other);
                assert_eq!(settings.switch(other), kept, "byte {at}, {other:?}");
            }
        }
    }
}

#[test]
fn each_value_byte_of_the_status_gives_its_value() {
    assert_eq!(captured_with(23, 4).ambient_level, Some(4));
    assert_eq!(captured_with(24, 3).anc_level, Some(3));
    assert_eq!(captured_with(25, 0).balance, Some(0));
    assert_eq!(captured_with(25, 32).balance, Some(32));
    assert_eq!(captured_with(9, 5).equalizer, Some(EqPreset::TrebleBoost));
    assert_eq!(captured_with(9, 6).equalizer, None);
    assert_eq!(captured_with(12, 3).noise, Some(NoiseMode::Adaptive));
    assert_eq!(
        captured_with(11, 0x12).touch_hold,
        Sides { left: 1, right: 2 }
    );
    assert_eq!(
        captured_with(NOISE_CYCLE_AT, 0x3c).noise_cycle,
        Some(Sides {
            left: 0x3,
            right: 0xc,
        })
    );
    let only_answering = captured_with(GESTURES_AT, 0x10);
    assert_eq!(only_answering.switch(Switch::MediaControls), Some(false));
    assert_eq!(only_answering.switch(Switch::AnswerCalls), Some(true));
    assert_eq!(only_answering.switch(Switch::DeclineCalls), Some(false));
    let only_swiping = captured_with(GESTURES_AT, 0x40);
    assert_eq!(only_swiping.switch(Switch::MediaControls), Some(true));
}

#[test]
fn a_switch_is_on_at_one_only_and_in_ear_detection_for_calls_at_zero_only() {
    for byte in [0, 2, 0xff] {
        let settings = captured_with(26, byte);
        assert_eq!(settings.switch(VOICE_DETECT), Some(false), "{byte}");
    }
    for byte in [1, 2, 0xff] {
        let settings = captured_with(34, byte);
        assert_eq!(settings.switch(IN_EAR_CALLS), Some(false), "{byte}");
    }
}

#[test]
fn a_status_that_ends_before_a_byte_leaves_that_setting_out() {
    let payload = captured();
    let last_byte_of = [
        (VOICE_DETECT, 26),
        (NOISE_WITH_ONE_EARBUD, 28),
        (IN_EAR_CALLS, 34),
        (PAUSE_MEDIA, 46),
        (ADJUST_SOUND_TO_FIT, 49),
        (SIREN_DETECT, 52),
    ];
    for (switch, at) in last_byte_of {
        let without = settings_in(&payload[..at]);
        assert_eq!(without.switch(switch), None, "{switch:?}");
        let with = settings_in(&payload[..=at]);
        assert!(with.switch(switch).is_some(), "{switch:?}");
    }
    let levels = |bytes: usize| {
        let settings = settings_in(&payload[..bytes]);
        (settings.ambient_level, settings.anc_level, settings.balance)
    };
    assert_eq!(levels(23), (None, None, None));
    assert_eq!(levels(24), (Some(2), None, None));
    assert_eq!(levels(25), (Some(2), Some(4), None));
    assert_eq!(levels(26), (Some(2), Some(4), Some(16)));
}

#[test]
fn the_shortest_status_read_ends_with_the_noise_mode() {
    let payload = captured();
    let layout = StatusLayout::BUDS4_PRO;
    let shortest = settings_in(&payload[..HEAD_BYTES]);
    assert_eq!(shortest.noise, Some(NoiseMode::Anc));
    assert_eq!(shortest.equalizer, Some(EqPreset::Normal));
    assert_eq!(shortest.touch_hold, Sides { left: 2, right: 2 });
    let one_short = &payload[..HEAD_BYTES - 1];
    assert_eq!(Settings::in_extended_status(one_short, layout), None);
    assert_eq!(Settings::in_extended_status(&[], layout), None);
}

#[test]
fn a_status_that_ends_before_the_cycle_leaves_it_out_and_keeps_the_gestures() {
    let payload = captured();
    let before_the_cycle = settings_in(&payload[..NOISE_CYCLE_AT]);
    assert_eq!(before_the_cycle.noise_cycle, None);
    assert_eq!(before_the_cycle.switch(Switch::MediaControls), Some(true));
    let with_the_cycle = settings_in(&payload[..=NOISE_CYCLE_AT]);
    assert_eq!(with_the_cycle.noise_cycle, Some(Sides::of_nibbles(0x9a)));
}

#[test]
fn a_model_whose_status_carries_no_gestures_or_cycle_holds_none_and_changes_none() {
    let payload = captured();
    let without = [
        StatusLayout::BUDS2,
        StatusLayout::BUDS2_PRO,
        StatusLayout::BUDS_FE,
        StatusLayout::BUDS3_PRO,
    ];
    let gestures = [
        Switch::MediaControls,
        Switch::AnswerCalls,
        Switch::DeclineCalls,
    ];
    for layout in without {
        let settings = settings_of(layout, &payload);
        assert_eq!(settings.noise_cycle, None, "{layout:?}");
        for gesture in gestures {
            assert_eq!(settings.switch(gesture), None, "{layout:?} {gesture:?}");
            assert_eq!(settings.switched(gesture, false), None, "{layout:?}");
        }
    }
    for layout in [StatusLayout::BUDS4, StatusLayout::BUDS4_PRO] {
        let settings = settings_of(layout, &payload);
        assert_eq!(settings.noise_cycle, Some(Sides::of_nibbles(0x9a)));
        for gesture in gestures {
            assert_eq!(settings.switch(gesture), Some(true), "{layout:?}");
        }
    }
}

#[test]
fn changing_a_switch_sends_the_switches_that_share_its_message_as_they_are_held() {
    let settings = settings_in(&captured());
    assert_eq!(
        settings.switched(Switch::DeclineCalls, false),
        Some(Setting::Gestures(Gestures::in_status(
            EVERY_GESTURE_BUT_DECLINE
        )))
    );
    assert_eq!(
        settings.switched(Switch::MediaControls, false),
        Some(Setting::Gestures(Gestures::in_status(NO_MEDIA_GESTURE)))
    );
    assert_eq!(
        settings.switched(IN_EAR_CALLS, false),
        Some(flag(Flag::InEarCalls, false))
    );
}

#[test]
fn a_switch_the_status_did_not_report_cannot_be_changed() {
    let payload = captured();
    let short = settings_in(&payload[..46]);
    assert_eq!(short.switched(PAUSE_MEDIA, true), None);
    assert_eq!(short.switched(SIREN_DETECT, true), None);
    assert_eq!(
        short.switched(IN_EAR_CALLS, true),
        Some(flag(Flag::InEarCalls, true))
    );
}

#[test]
fn a_held_setting_replaces_the_value_and_keeps_the_others() {
    let mut settings = settings_in(&captured());
    let cycle = Sides {
        left: 0x6,
        right: 0xa,
    };
    settings.hold(Setting::Noise(NoiseMode::Adaptive));
    settings.hold(Setting::AncLevel(1));
    settings.hold(Setting::Balance(0));
    settings.hold(Setting::NoiseCycle(cycle));
    settings.hold(Setting::Gestures(Gestures::in_status(NO_MEDIA_GESTURE)));
    settings.hold(flag(Flag::InEarCalls, false));
    settings.hold(Setting::TouchHold {
        actions: Sides { left: 1, right: 2 },
        assistants: Some(Sides::both(0)),
    });
    assert_eq!(settings.noise, Some(NoiseMode::Adaptive));
    assert_eq!(settings.anc_level, Some(1));
    assert_eq!(settings.balance, Some(0));
    assert_eq!(settings.noise_cycle, Some(cycle));
    assert_eq!(settings.touch_hold, Sides { left: 1, right: 2 });
    assert_eq!(settings.switch(Switch::MediaControls), Some(false));
    assert_eq!(settings.switch(Switch::AnswerCalls), Some(true));
    assert_eq!(settings.switch(IN_EAR_CALLS), Some(false));
    assert_eq!(settings.switch(ADJUST_SOUND_TO_FIT), Some(true));
    assert_eq!(settings.ambient_level, Some(2));
    assert_eq!(settings.equalizer, Some(EqPreset::Normal));
    settings.hold(Setting::AmbientLevel(4));
    assert_eq!(settings.ambient_level, Some(4));
}
