use super::*;

const ONE: Table = Table::One;
const TWO: Table = Table::Two;
const V1: Generation = Generation::V1;
const V2: Generation = Generation::V2;

const LISTED: &[(&str, Table, &[u8])] = &[
    ("factory reset", ONE, &[0xf8, 0x09, 0x01]),
    ("factory reset off", ONE, &[0xf8, 0x09, 0x00]),
    ("V1 firmware update status", ONE, &[0x34, 0x00, 0x00]),
    ("V1 firmware update param", ONE, &[0x38, 0x00, 0x00]),
    ("V2 firmware update, first id", ONE, &[0x30, 0x00]),
    ("V2 firmware data", ONE, &[0x3e, 0x00, 0x01]),
    ("V2 firmware update, last id", ONE, &[0x3f, 0x00]),
    ("serial number", ONE, &[0x36, 0x00]),
    ("unpair a paired device", TWO, &[0x3c, 0x00, 0x02]),
    ("pairing mode", TWO, &[0x34, 0x00, 0x01]),
    ("switch source", TWO, &[0x38, 0x00, 0x01]),
    ("factory power off", ONE, &[0x24, 0x03, 0xff]),
    ("V2 power off", ONE, &[0x24, 0x03, 0x01]),
    ("V1 power off", ONE, &[0x22, 0x00, 0x01]),
    ("V2 link control", ONE, &[0x24, 0x07, 0x00]),
    ("V1 link control", ONE, &[0x2e, 0x00, 0x00]),
    (
        "positive answer that reboots",
        ONE,
        &[0x98, 0x00, 0x16, 0x01],
    ),
    (
        "positive answer for multipoint",
        ONE,
        &[0x98, 0x00, 0x06, 0x01],
    ),
    (
        "positive answer for key assignment",
        ONE,
        &[0x98, 0x01, 0x02, 0x01],
    ),
    ("negative answer", ONE, &[0x98, 0x00, 0x06, 0x00]),
    ("V2 voice assistant", ONE, &[0xf8, 0x04, 0x01]),
    ("V2 voice assistant, other value", ONE, &[0xf8, 0x04, 0x00]),
    ("log notifier", ONE, &[0xc4, 0x00, 0x01]),
    ("V1 test command", ONE, &[0xff, 0x00]),
    ("V2 test command", ONE, &[0x0f, 0x00]),
    ("noise status", ONE, &[0x64, 0x02, 0x00]),
    ("noise test mode, asked", ONE, &[0x66, 0x40]),
    (
        "noise test mode, set",
        ONE,
        &[0x68, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    ),
    ("face tap test mode", ONE, &[0xf8, 0x0b, 0x00]),
    ("LE audio, first id of table one", ONE, &[0x40, 0x00]),
    ("LE audio, last id of table one", ONE, &[0x4d, 0x00]),
    ("LE audio, first id of table two", TWO, &[0x60, 0x00]),
    ("LE audio, last id of table two", TWO, &[0x69, 0x00]),
    ("headset's own address", ONE, &[0x1c, 0x00]),
    (
        "capability info, which holds an address",
        ONE,
        &[0x02, 0x00],
    ),
    ("paired devices", TWO, &[0x36, 0x00]),
    ("paired devices by class", TWO, &[0x36, 0x02]),
];

const NOT_BUILT: &[(&str, Table, &[u8])] = &[
    ("volume", ONE, &[0xa8, 0x01, 0x20, 0x10]),
    ("sound position", ONE, &[0x48, 0x02, 0x00]),
    (
        "V1 custom bands",
        ONE,
        &[0x58, 0x01, 0xff, 0x06, 10, 10, 10, 10, 10, 10],
    ),
    (
        "older V2 noise",
        ONE,
        &[0x68, 0x15, 0x01, 0x01, 0x00, 0x00, 0x0a],
    ),
    (
        "ambient only noise",
        ONE,
        &[0x68, 0x22, 0x01, 0x01, 0x00, 0x0a],
    ),
    (
        "V2 wind noise",
        ONE,
        &[0x68, 0x17, 0x01, 0x01, 0x00, 0x03, 0x00, 0x0a],
    ),
    (
        "auto power off without wearing",
        ONE,
        &[0x28, 0x04, 0x11, 0x00],
    ),
    ("touch assignment", ONE, &[0xf8, 0x06, 0x02, 0x00, 0x00]),
    ("quick access", ONE, &[0xf8, 0x0d, 0x02, 0x00, 0x00]),
    ("V1 speak to chat", ONE, &[0xf8, 0x05, 0x01, 0x01]),
    ("wearing status", TWO, &[0x32, 0x00]),
    ("table one EQ on table two", TWO, &[0x58, 0x00, 0x16, 0x00]),
    ("table two voice guidance on table one", ONE, &[0x46, 0x01]),
    ("unknown id", ONE, &[0x7f, 0x00]),
];

fn refused(table: Table, payload: &[u8]) -> bool {
    let bytes = frame::encoded(Kind::Data(table), 0, payload);
    let never_sent = Err(NeverSent(payload.to_vec()));
    let by_either = |generation| sendable(generation, table, payload) == never_sent;
    GENERATIONS.into_iter().all(by_either) && frame_never_sent(&bytes)
}

fn listed(table: Table, payload: &[u8]) -> bool {
    let by_either = |generation| on_the_list(generation, table, payload);
    GENERATIONS.into_iter().all(by_either)
}

#[test]
fn every_line_of_the_never_send_list_is_on_the_list_and_refused() {
    for &(what, table, payload) in LISTED {
        assert!(refused(table, payload), "{what}");
        if payload[0] != 0x02 {
            assert!(listed(table, payload), "{what}");
        }
    }
}

#[test]
fn what_no_built_row_sends_is_refused() {
    for &(what, table, payload) in NOT_BUILT {
        assert!(refused(table, payload), "{what}");
    }
}

#[test]
fn every_id_of_the_firmware_and_le_audio_ranges_is_on_the_list() {
    for id in (0x30..=0x3f).chain(0x40..=0x4d) {
        assert!(listed(ONE, &[id, 0x00]), "{id:#04x}");
    }
    for id in 0x60..=0x69 {
        assert!(listed(TWO, &[id, 0x00]), "{id:#04x}");
    }
}

#[test]
fn the_v1_auto_power_off_set_passes_on_v1_alone_and_the_voice_assistant_nowhere() {
    let auto_power_off = [0xf8, 0x04, 0x01, 0x11, 0x00];
    assert_eq!(sendable(V1, ONE, &auto_power_off), Ok(()));
    assert!(on_the_list(V2, ONE, &auto_power_off));
    let never_sent = Err(NeverSent(auto_power_off.to_vec()));
    assert_eq!(sendable(V2, ONE, &auto_power_off), never_sent);
    assert!(refused(ONE, &[0xf8, 0x04, 0x01]));
    assert!(refused(ONE, &[0xf8, 0x04, 0x00, 0x11, 0x00]));
    assert!(refused(ONE, &[0xf8, 0x04, 0x01, 0x11]));
    assert!(refused(ONE, &[0xf8, 0x04, 0x01, 0x11, 0x00, 0x00]));
}

#[test]
fn the_v2_battery_question_passes_on_v2_alone_and_the_v1_power_off_nowhere() {
    for kind in [0x00, 0x01, 0x02, 0x08, 0x09, 0x0a] {
        let battery = [0x22, kind];
        assert_eq!(sendable(V2, ONE, &battery), Ok(()), "{kind:#04x}");
        assert!(on_the_list(V1, ONE, &battery), "{kind:#04x}");
        let never_sent = Err(NeverSent(battery.to_vec()));
        assert_eq!(sendable(V1, ONE, &battery), never_sent, "{kind:#04x}");
    }
    assert!(refused(ONE, &[0x22, 0x03]));
    assert!(refused(ONE, &[0x22, 0x00, 0x01]));
    assert!(refused(ONE, &[0x22]));
}

#[test]
fn the_check_of_the_bytes_alone_passes_what_either_generation_sends() {
    let sent_by_one: [&[u8]; 4] = [
        &[0x22, 0x00],
        &[0xf8, 0x04, 0x01, 0x11, 0x00],
        &[0x10, 0x00],
        &[0x12, 0x02],
    ];
    for payload in sent_by_one {
        let bytes = frame::encoded(Kind::Data(ONE), 0, payload);
        assert!(!frame_never_sent(&bytes), "{payload:02x?}");
        let passes = |generation: &Generation| sendable(*generation, ONE, payload).is_ok();
        assert_eq!(GENERATIONS.into_iter().filter(passes).count(), 1);
    }
}

#[test]
fn a_frame_with_an_empty_payload_is_never_sent_unless_it_is_an_ack() {
    assert!(refused(ONE, &[]));
    assert!(refused(TWO, &[]));
    assert!(!frame_never_sent(&frame::encoded(Kind::Ack, 0, &[])));
    assert!(frame_never_sent(&frame::encoded(Kind::Ack, 0, &[0x00])));
}

#[test]
fn only_one_whole_frame_and_nothing_around_it_is_sent() {
    let whole = frame::encoded(Kind::Data(ONE), 0, &[0x00, 0x00]);
    assert!(!frame_never_sent(&whole));
    assert!(frame_never_sent(&[]));
    assert!(frame_never_sent(&whole[..whole.len() - 1]));
    assert!(frame_never_sent(&whole[1..]));
    let twice = [whole.clone(), whole.clone()].concat();
    assert!(frame_never_sent(&twice));
    let before = [vec![0x00], whole.clone()].concat();
    assert!(frame_never_sent(&before));
    let after = [whole.clone(), vec![0x00]].concat();
    assert!(frame_never_sent(&after));
    let followed_by_a_reset = frame::encoded(Kind::Data(ONE), 0, &[0xf8, 0x09, 0x01]);
    assert!(frame_never_sent(&[whole, followed_by_a_reset].concat()));
}
