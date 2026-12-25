use super::parse::FIRMWARE_CHARS_AT_MOST;
use super::parse::battery;
use super::parse::firmware;
use super::parse::noise;
use super::*;
use crate::captures;
use crate::captures::bytes;
use crate::frame;
use crate::frame::FIRST_FSN;

fn heard(capture: &str) -> Option<Heard> {
    let frame = frame::the_one_frame_in(&bytes(capture)).expect("a whole frame");
    Heard::in_frame(&frame)
}

fn charge(percent: u8) -> Charge {
    Charge {
        percent,
        charging: false,
    }
}

fn noise_heard(mode: NoiseMode, strength: Option<Strength>) -> Heard {
    Heard::Noise { mode, strength }
}

#[test]
fn a_captured_battery_answer_or_push_lists_the_parts_it_carries() {
    let sixty = charge(60);
    let buds = vec![(Part::Left, sixty), (Part::Right, sixty)];
    assert_eq!(
        heard(captures::EAR3_BATTERY_BUDS),
        Some(Heard::Battery(buds.clone()))
    );
    let with_case = [buds, vec![(Part::Case, charge(80))]].concat();
    assert_eq!(
        heard(captures::EAR3_BATTERY_ALL),
        Some(Heard::Battery(with_case.clone()))
    );
    assert_eq!(
        heard(captures::EAR3_BATTERY_PUSH),
        Some(Heard::Battery(with_case))
    );
    let right = vec![(Part::Right, sixty)];
    assert_eq!(
        heard(captures::EAR3_BATTERY_RIGHT),
        Some(Heard::Battery(right))
    );
    let full = vec![
        (Part::Left, charge(100)),
        (Part::Right, charge(100)),
        (Part::Case, charge(85)),
    ];
    assert_eq!(
        heard(captures::CMF_BUDS2_BATTERY_PUSH),
        Some(Heard::Battery(full))
    );
    let single = vec![(Part::Single, charge(15))];
    assert_eq!(
        heard(captures::HEADPHONE_PRO_BATTERY),
        Some(Heard::Battery(single.clone()))
    );
    assert_eq!(
        heard(captures::HEADPHONE_PRO_BATTERY_PUSH),
        Some(Heard::Battery(single))
    );
}

#[test]
fn the_top_bit_of_a_battery_level_says_charging() {
    let left = Charge {
        percent: 60,
        charging: true,
    };
    let cells = vec![(Part::Left, left), (Part::Right, charge(60))];
    assert_eq!(
        heard(captures::BUILT_BATTERY_LEFT_CHARGING),
        Some(Heard::Battery(cells))
    );
}

#[test]
fn a_battery_payload_whose_count_does_not_fit_is_not_read() {
    let unfit: [&[u8]; 3] = [&[], &[2, 2, 60], &[1, 2, 60, 3]];
    for payload in unfit {
        assert_eq!(battery(payload), None, "{payload:?}");
    }
    assert_eq!(battery(&[2, 9, 60, 2, 101]), Some(Vec::new()));
}

#[test]
fn a_captured_noise_answer_or_push_gives_the_mode_and_the_last_strength() {
    let high = NoiseMode::Cancelling(Strength::High);
    let adaptive = NoiseMode::Cancelling(Strength::Adaptive);
    assert_eq!(
        heard(captures::NOISE_TRANSPARENCY_LAST_ADAPTIVE),
        Some(noise_heard(
            NoiseMode::Transparency,
            Some(Strength::Adaptive)
        ))
    );
    assert_eq!(
        heard(captures::NOISE_HIGH),
        Some(noise_heard(high, Some(Strength::High)))
    );
    assert_eq!(
        heard(captures::NOISE_ADAPTIVE),
        Some(noise_heard(adaptive, Some(Strength::Adaptive)))
    );
    assert_eq!(
        heard(captures::NOISE_OFF_LAST_HIGH),
        Some(noise_heard(NoiseMode::Off, Some(Strength::High)))
    );
    assert_eq!(
        heard(captures::EAR3_NOISE_PUSH_OFF),
        Some(noise_heard(NoiseMode::Off, None))
    );
    assert_eq!(
        heard(captures::CMF_BUDS2_NOISE_PUSH_ADAPTIVE),
        Some(noise_heard(adaptive, Some(Strength::Adaptive)))
    );
}

#[test]
fn a_noise_payload_with_an_unknown_mode_or_a_broken_triplet_is_not_read() {
    let unread: [&[u8]; 5] = [&[], &[1, 6, 0], &[1, 0xfd, 0], &[1, 5], &[2, 1, 0]];
    for payload in unread {
        assert_eq!(noise(payload), None, "{payload:?}");
    }
}

#[test]
fn a_captured_latency_answer_says_on_or_off() {
    assert_eq!(heard(captures::LATENCY_ON), Some(Heard::LowLatency(true)));
    assert_eq!(heard(captures::LATENCY_OFF), Some(Heard::LowLatency(false)));
    assert_eq!(
        heard(captures::CMF_BUDS2_LATENCY_UNASKED),
        Some(Heard::LowLatency(true))
    );
    assert_eq!(
        heard(captures::BUILT_LATENCY_NEVER_SET),
        Some(Heard::LowLatency(false))
    );
}

#[test]
fn acknowledgements_and_frames_nothing_reads_carry_no_state() {
    let unread = [
        captures::NOISE_ACK,
        captures::EAR3_LATENCY_ACK,
        captures::CMF_BUDS2_LATENCY_ACK,
        captures::CODEC_FLAG,
        captures::EAR3_CASE_EVENT,
        captures::HEADPHONE_PRO_UNKNOWN,
        captures::BUILT_PRESET_ACK,
    ];
    for capture in unread {
        assert_eq!(heard(capture), None, "{capture}");
    }
}

#[test]
fn the_device_info_answer_is_heard_and_none_of_it_is_kept() {
    assert_eq!(heard(captures::BUILT_DEVICE_INFO), Some(Heard::DeviceInfo));
}

#[test]
fn the_answers_built_from_the_documented_layouts_are_read() {
    assert_eq!(heard(captures::BUILT_IN_EAR_ON), Some(Heard::InEar(true)));
    assert_eq!(heard(captures::BUILT_IN_EAR_OFF), Some(Heard::InEar(false)));
    let classical = HeldPreset::Known(Preset::Classical);
    assert_eq!(
        heard(captures::BUILT_PRESET_CLASSICAL),
        Some(Heard::Preset(classical))
    );
    assert_eq!(
        heard(captures::BUILT_PRESET_ZERO),
        Some(Heard::Preset(HeldPreset::Known(Preset::Dirac)))
    );
    let off = Heard::Bass {
        on: false,
        level: 2,
    };
    assert_eq!(heard(captures::BUILT_BASS_OFF_FIRST_STEP), Some(off));
    let on = Heard::Bass { on: true, level: 6 };
    assert_eq!(heard(captures::BUILT_BASS_ON_THIRD_STEP), Some(on));
    let version = Heard::Firmware("1.0.1.68".into());
    assert_eq!(heard(captures::BUILT_FIRMWARE), Some(version));
}

#[test]
fn a_preset_byte_is_a_known_preset_or_other_and_dirac_is_read_under_both_its_bytes() {
    assert_eq!(Preset::Dirac.wire(), 7);
    assert_eq!(HeldPreset::of_wire(0), HeldPreset::Known(Preset::Dirac));
    for byte in [8, 9, 0xff] {
        assert_eq!(HeldPreset::of_wire(byte), HeldPreset::Other, "{byte}");
    }
    assert_eq!(HeldPreset::Other.key_and_name(), ("other", "Other"));
    let dirac = HeldPreset::Known(Preset::Dirac).key_and_name();
    assert_eq!(dirac, ("dirac", "Dirac Opteo"));
    for preset in Preset::ALL {
        assert_eq!(
            HeldPreset::of_wire(preset.wire()),
            HeldPreset::Known(preset)
        );
    }
}

#[test]
fn a_firmware_answer_that_is_not_short_printable_text_is_not_read() {
    assert_eq!(firmware(b""), None);
    assert_eq!(firmware(b"1.0\n2"), None);
    assert_eq!(firmware(&[0xff, 0x31]), None);
    assert_eq!(firmware(&[b'1'; FIRMWARE_CHARS_AT_MOST + 1]), None);
}

#[test]
fn a_bass_step_is_twice_its_place_on_the_wire() {
    let wires: Vec<u8> = (0..=u64::from(BassStep::LAST))
        .filter_map(BassStep::of_index)
        .map(BassStep::wire)
        .collect();
    assert_eq!(wires, [2, 4, 6, 8, 10]);
    assert_eq!(BassStep::of_index(5), None);
    for level in [0, 1, 5, 12] {
        assert_eq!(BassStep::of_wire(level), None, "{level}");
    }
    assert_eq!(BassStep::of_wire(6).map(BassStep::index), Some(2));
}

fn assert_frames(frames: &[(Request, &str)]) {
    for &(request, expected) in frames {
        assert_eq!(request.frame(FIRST_FSN), Ok(bytes(expected)), "{request:?}");
    }
}

#[test]
fn every_get_sent_is_the_captured_or_computed_frame() {
    assert_frames(&[
        (Request::Ask(Query::DeviceInfo), captures::ASK_DEVICE_INFO),
        (Request::Ask(Query::Battery), captures::ASK_BATTERY),
        (Request::Ask(Query::Noise), captures::ASK_NOISE),
        (Request::Ask(Query::LowLatency), captures::ASK_LOW_LATENCY),
        (
            Request::Ask(Query::Firmware),
            "55 60 01 42 c0 00 00 01 61 10",
        ),
        (Request::Ask(Query::InEar), "55 60 01 0e c0 00 00 01 70 de"),
        (Request::Ask(Query::Preset), "55 60 01 50 c0 00 00 01 d9 13"),
        (Request::Ask(Query::Bass), "55 60 01 4e c0 00 00 01 71 11"),
        (Request::Ask(Query::Ring), captures::BUILT_ASK_RING),
    ]);
}

#[test]
fn every_noise_and_latency_set_is_the_captured_frame() {
    let high = NoiseMode::Cancelling(Strength::High);
    assert_frames(&[
        (
            Request::Set(Setting::Noise(NoiseMode::Off)),
            captures::SET_NOISE_OFF,
        ),
        (
            Request::Set(Setting::Noise(NoiseMode::Transparency)),
            captures::SET_NOISE_TRANSPARENCY,
        ),
        (Request::Set(Setting::Noise(high)), captures::SET_NOISE_HIGH),
        (
            Request::Set(Setting::Noise(NoiseMode::Cancelling(Strength::Mid))),
            captures::SET_NOISE_MID,
        ),
        (
            Request::Set(Setting::Noise(NoiseMode::Cancelling(Strength::Low))),
            captures::SET_NOISE_LOW,
        ),
        (
            Request::Set(Setting::Noise(NoiseMode::Cancelling(Strength::Adaptive))),
            captures::SET_NOISE_ADAPTIVE,
        ),
        (
            Request::Set(Setting::LowLatency(true)),
            captures::SET_LATENCY_ON,
        ),
        (
            Request::Set(Setting::LowLatency(false)),
            captures::SET_LATENCY_OFF,
        ),
    ]);
}

#[test]
fn every_other_set_is_the_computed_frame() {
    let step = |index| BassStep::of_index(index).expect("a step");
    assert_frames(&[
        (
            Request::Set(Setting::InEar(false)),
            "55 60 01 04 f0 03 00 01 01 01 00 b8 64",
        ),
        (
            Request::Set(Setting::InEar(true)),
            "55 60 01 04 f0 03 00 01 01 01 01 79 a4",
        ),
        (
            Request::Set(Setting::Preset(Preset::Electronic)),
            "55 60 01 1d f0 02 00 01 02 00 fa 09",
        ),
        (
            Request::Set(Setting::Preset(Preset::Custom)),
            "55 60 01 1d f0 02 00 01 06 00 f8 c9",
        ),
        (
            Request::Set(Setting::Preset(Preset::Dirac)),
            captures::BUILT_SET_DIRAC,
        ),
        (
            Request::Set(Setting::Bass {
                on: true,
                step: step(1),
            }),
            "55 60 01 51 f0 02 00 01 01 04 76 fe",
        ),
        (
            Request::Set(Setting::Bass {
                on: false,
                step: step(0),
            }),
            "55 60 01 51 f0 02 00 01 00 02 f7 6c",
        ),
    ]);
}

#[test]
fn every_ring_sent_is_the_computed_frame() {
    assert_frames(&[
        (
            Request::Ring {
                side: None,
                on: true,
            },
            "55 60 01 02 f0 01 00 01 01 5f 10",
        ),
        (
            Request::Ring {
                side: None,
                on: false,
            },
            "55 60 01 02 f0 01 00 01 00 9e d0",
        ),
        (
            Request::Ring {
                side: Some(Side::Left),
                on: true,
            },
            "55 60 01 02 f0 02 00 01 02 01 d5 08",
        ),
        (
            Request::Ring {
                side: Some(Side::Left),
                on: false,
            },
            "55 60 01 02 f0 02 00 01 02 00 14 c8",
        ),
        (
            Request::Ring {
                side: Some(Side::Right),
                on: true,
            },
            "55 60 01 02 f0 02 00 01 03 01 d4 98",
        ),
    ]);
}
