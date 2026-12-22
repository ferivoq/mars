use super::*;
use crate::characteristic::USED;

const NAMED: &[&str] = &[
    "00001100-d102-11e1-9b23-00025b00a5a5",
    "00001101-d102-11e1-9b23-00025b00a5a5",
    "00001102-d102-11e1-9b23-00025b00a5a5",
    "00001103-d102-11e1-9b23-00025b00a5a5",
    "0000aa02-0000-1000-8000-00805f9b34fb",
    "00000001-1337-1dea-feed-c0ffee70c0de",
    "0000aa04-0000-1000-8000-00805f9b34fb",
    "00000003-1337-1dea-feed-c0ffee70c0de",
    "00000034-1337-1dea-feed-c0ffee70c0de",
    "0000aa05-0000-1000-8000-00805f9b34fb",
    "00000004-1337-1dea-feed-c0ffee70c0de",
    "0000aa08-0000-1000-8000-00805f9b34fb",
    "00000007-1337-1dea-feed-c0ffee70c0de",
    "0000aa10-0000-1000-8000-00805f9b34fb",
    "00000009-1337-1dea-feed-c0ffee70c0de",
    "0000aa12-0000-1000-8000-00805f9b34fb",
    "0000000b-1337-1dea-feed-c0ffee70c0de",
    "0000aa14-0000-1000-8000-00805f9b34fb",
    "0000000d-1337-1dea-feed-c0ffee70c0de",
    "0000aa29-0000-1000-8000-00805f9b34fb",
    "0000001b-1337-1dea-feed-c0ffee70c0de",
    "0000aa2b-0000-1000-8000-00805f9b34fb",
    "0000001d-1337-1dea-feed-c0ffee70c0de",
    "00000030-1337-1dea-feed-c0ffee70c0de",
    "00000032-1337-1dea-feed-c0ffee70c0de",
    "00000033-1337-1dea-feed-c0ffee70c0de",
    "0000003a-1337-1dea-feed-c0ffee70c0de",
    "0000003d-1337-1dea-feed-c0ffee70c0de",
    "00000044-1337-1dea-feed-c0ffee70c0de",
    "00000045-1337-1dea-feed-c0ffee70c0de",
    "00000048-1337-1dea-feed-c0ffee70c0de",
    "7a573e5d-9330-4d9b-8660-63c33fc50101",
    "7a573e5d-9330-4d9b-8660-63c33fc50102",
    "7a573e5d-9330-4d9b-8660-63c33fc50103",
    "00002a25-0000-1000-8000-00805f9b34fb",
    "00002a00-0000-1000-8000-00805f9b34fb",
];

const VALUES: [&[u8]; 6] = [&[], &[0], &[1], &[0xff], &[0, 0], &[0; 8]];

fn write(uuid: &'static str, value: &[u8]) -> Operation {
    Operation::Write {
        characteristic: uuid,
        value: value.to_vec(),
    }
}

fn passes(characteristic: Characteristic, value: &[u8]) -> bool {
    let writable = writable(characteristic, value);
    for &uuid in characteristic.uuids() {
        assert_eq!(!never_sent(&write(uuid, value)), writable, "{uuid}");
    }
    writable
}

fn passes_only(characteristic: Characteristic, legal: &[&[u8]]) {
    let mut tried: Vec<Vec<u8>> = vec![Vec::new(), vec![0; 4], vec![0; 9]];
    tried.extend((0..=255).map(|byte| vec![byte]));
    tried.extend((0..=255).map(|byte| vec![byte, 0]));
    tried.extend(legal.iter().map(|value| value.to_vec()));
    for value in tried {
        let expected = legal.contains(&value.as_slice());
        assert_eq!(passes(characteristic, &value), expected, "{value:02x?}");
    }
}

#[test]
fn every_named_characteristic_is_refused_with_any_value_and_is_never_read() {
    for &uuid in NAMED {
        assert!(!USED.contains(&uuid), "{uuid}");
        assert!(never_sent(&Operation::Read(uuid)), "{uuid}");
        for value in VALUES {
            assert!(never_sent(&write(uuid, value)), "{uuid} {value:02x?}");
        }
    }
}

#[test]
fn an_empty_value_is_never_written_anywhere() {
    for characteristic in Characteristic::ALL {
        assert!(!passes(characteristic, &[]), "{characteristic:?}");
    }
}

#[test]
fn battery_and_about_are_read_and_never_written() {
    let read_only = [
        Characteristic::Battery,
        Characteristic::RightBattery,
        Characteristic::LeftBattery,
        Characteristic::CaseBattery,
        Characteristic::Firmware,
        Characteristic::Model,
    ];
    for characteristic in read_only {
        for value in VALUES {
            assert!(!passes(characteristic, value));
        }
    }
}

#[test]
fn every_used_characteristic_may_be_read() {
    for &uuid in USED {
        assert!(!never_sent(&Operation::Read(uuid)), "{uuid}");
    }
}

#[test]
fn a_tone_is_one_of_the_three_bytes() {
    passes_only(Characteristic::Tone, &[&[0], &[1], &[2]]);
}

#[test]
fn a_noise_mode_is_one_of_the_three_bytes() {
    passes_only(Characteristic::Noise, &[&[0], &[1], &[2]]);
}

#[test]
fn a_placement_is_one_of_the_six_bytes() {
    passes_only(
        Characteristic::Placement,
        &[&[0], &[1], &[2], &[3], &[4], &[5]],
    );
}

#[test]
fn a_battery_preservation_level_is_one_of_the_four_bytes() {
    passes_only(Characteristic::Preservation, &[&[0], &[1], &[2], &[3]]);
}

#[test]
fn a_switch_is_zero_or_one_and_stack_mode_never_gets_its_failure_values() {
    let switches = [
        Characteristic::Stack,
        Characteristic::NightMode,
        Characteristic::TouchLock,
    ];
    for characteristic in switches {
        passes_only(characteristic, &[&[0], &[1]]);
    }
}

#[test]
fn a_noise_level_is_one_byte_up_to_a_hundred() {
    for characteristic in [Characteristic::Transparency, Characteristic::Cancelling] {
        for level in 0..=255 {
            assert_eq!(passes(characteristic, &[level]), level <= 100, "{level}");
        }
        assert!(!passes(characteristic, &[50, 50]));
    }
}

#[test]
fn bass_and_treble_go_out_in_the_eight_byte_form_only() {
    let legal: &[u8] = &[10, 0xff, 0xff, 0xff, 0, 0, 0, 0];
    passes_only(Characteristic::TwoBand, &[legal]);
    assert!(!passes(Characteristic::TwoBand, &[10, 0xff, 0xff, 0xff, 0]));
    assert!(!passes(Characteristic::TwoBand, &[5, 5, 5, 5, 5, 0, 0, 0]));
    assert!(!passes(
        Characteristic::TwoBand,
        &[11, 0xff, 0xff, 0xff, 0, 0, 0, 0]
    ));
}

#[test]
fn the_custom_bands_go_out_as_five_levels_only() {
    let legal: &[u8] = &[0, 2, 5, 8, 10];
    passes_only(Characteristic::CustomEq, &[legal]);
    assert!(!passes(Characteristic::CustomEq, &[0, 2, 5, 8, 11]));
    assert!(!passes(
        Characteristic::CustomEq,
        &[0, 2, 5, 8, 10, 0, 0, 0]
    ));
}

#[test]
fn the_equalizer_takes_a_slot_pick_or_a_preset_for_a_slot_only() {
    let picks: [&[u8]; 3] = [&[0, 0], &[1, 0, 0], &[1, 2, 7]];
    passes_only(Characteristic::Equalizer, &picks);
    assert!(passes(Characteristic::Equalizer, &[0, 2]));
    assert!(!passes(Characteristic::Equalizer, &[0, 3]));
    assert!(!passes(Characteristic::Equalizer, &[1, 0, 8]));
    assert!(!passes(Characteristic::Equalizer, &[1, 3, 0]));
    assert!(!passes(Characteristic::Equalizer, &[2, 0, 0]));
}

#[test]
fn a_uuid_nobody_listed_is_never_read_or_written() {
    let stranger = "0000aa99-0000-1000-8000-00805f9b34fb";
    assert!(never_sent(&Operation::Read(stranger)));
    assert!(never_sent(&write(stranger, &[1])));
}
