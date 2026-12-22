use super::*;

#[test]
fn a_set_of_a_value_carries_its_id_and_the_value() {
    let hold = Sides { left: 2, right: 1 };
    let sets: [(Setting, u8, &[u8]); 9] = [
        (Setting::Noise(NoiseMode::Anc), 0x78, &[1]),
        (Setting::AmbientLevel(3), 0x84, &[3]),
        (Setting::AncLevel(3), 0x83, &[3]),
        (Setting::Balance(16), 0x8f, &[16]),
        (Setting::Equalizer(EqPreset::Dynamic), 0x86, &[3]),
        (
            Setting::TouchHold {
                actions: hold,
                assistants: None,
            },
            0x92,
            &[2, 1],
        ),
        (
            Setting::TouchHold {
                actions: hold,
                assistants: Some(Sides::both(0)),
            },
            0x92,
            &[2, 1, 0, 0],
        ),
        (
            Setting::NoiseCycle(Sides {
                left: 0x9,
                right: 0xa,
            }),
            0x79,
            &[0x9, 0xa],
        ),
        (
            Setting::Gestures(Gestures::in_status(EVERY_GESTURE_BUT_DECLINE)),
            0x90,
            &[1, 1, 1, 1, 1, 1, 0, 1, 1, 1],
        ),
    ];
    for (setting, id, payload) in sets {
        assert_eq!(setting.id(), id, "{setting:?}");
        assert_eq!(setting.payload(), payload, "{setting:?}");
    }
}

#[test]
fn a_set_of_a_switch_carries_its_id_and_one_byte_for_each_switch_it_sets() {
    let sets: [(Setting, u8, &[u8]); 7] = [
        (flag(Flag::VoiceDetect, true), 0x7a, &[1]),
        (flag(Flag::SirenDetect, true), 0xde, &[1]),
        (flag(Flag::NoiseWithOneEarbud, true), 0x6f, &[1]),
        (flag(Flag::AdjustSoundToFit, false), 0xda, &[0]),
        (flag(Flag::PauseMedia, true), 0x6c, &[1]),
        (flag(Flag::InEarCalls, true), 0x6e, &[0]),
        (flag(Flag::InEarCalls, false), 0x6e, &[1]),
    ];
    for (setting, id, payload) in sets {
        assert_eq!(setting.id(), id, "{setting:?}");
        assert_eq!(setting.payload(), payload, "{setting:?}");
    }
}

#[test]
fn an_acknowledgement_gives_the_value_the_buds_hold_under_the_id_that_set_it() {
    let hold = Sides { left: 2, right: 1 };
    let acknowledged: [(&[u8], Setting); 7] = [
        (&[0x84, 3], Setting::AmbientLevel(3)),
        (&[0x83, 2], Setting::AncLevel(2)),
        (&[0x8f, 20], Setting::Balance(20)),
        (&[0x86, 4], Setting::Equalizer(EqPreset::Clear)),
        (
            &[0x92, 2, 1],
            Setting::TouchHold {
                actions: hold,
                assistants: None,
            },
        ),
        (
            &[0x92, 2, 1, 0, 0],
            Setting::TouchHold {
                actions: hold,
                assistants: Some(Sides::both(0)),
            },
        ),
        (
            &[0x90, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1],
            Setting::Gestures(Gestures::in_status(EVERY_GESTURE_BUT_DECLINE)),
        ),
    ];
    for (payload, setting) in acknowledged {
        assert_eq!(Setting::acknowledged(payload), Some(setting), "{payload:?}");
    }
}

#[test]
fn the_byte_after_the_id_is_the_value_held_and_never_a_result() {
    let acknowledged: [(&[u8], Setting); 8] = [
        (&[0x84, 0], Setting::AmbientLevel(0)),
        (&[0x86, 0], Setting::Equalizer(EqPreset::Normal)),
        (&[0x7a, 0], flag(Flag::VoiceDetect, false)),
        (&[0x7a, 1], flag(Flag::VoiceDetect, true)),
        (&[0xde, 0], flag(Flag::SirenDetect, false)),
        (&[0x6c, 1], flag(Flag::PauseMedia, true)),
        (&[0x6e, 0], flag(Flag::InEarCalls, true)),
        (&[0x6e, 1], flag(Flag::InEarCalls, false)),
    ];
    for (payload, setting) in acknowledged {
        assert_eq!(Setting::acknowledged(payload), Some(setting), "{payload:?}");
    }
}

#[test]
fn an_acknowledgement_that_does_not_carry_the_setting_is_not_read() {
    let not_read: [&[u8]; 11] = [
        &[0x78, 0],
        &[0x78, 3],
        &[0x79, 0x9, 0xa],
        &[0xda, 1],
        &[0x86, 9],
        &[0x84],
        &[0x92, 1],
        &[0x90, 1, 1],
        &[0x50, 1],
        &[0x61, 1],
        &[],
    ];
    for payload in not_read {
        assert_eq!(Setting::acknowledged(payload), None, "{payload:?}");
    }
}
