use super::*;
use crate::captures;
use crate::captures::bytes;
use crate::frame::FIRST_FSN;

const NEVER_SENT_SETS: [u16; 26] = [
    0xf01c, 0xf01a, 0xf01b, 0xf014, 0xf00a, 0xf00d, 0xf010, 0xf011, 0xf015, 0xf04f, 0xf050, 0xf052,
    0xf05c, 0xf05f, 0xf060, 0xf061, 0xf065, 0xf068, 0xf06c, 0xf06d, 0xf075, 0xf003, 0xf041, 0xfc00,
    0xfc01, 0xfcff,
];
const NEVER_SENT_GETS: [u16; 11] = [
    0xc028, 0xc029, 0xc018, 0xc044, 0xc027, 0xc020, 0xc017, 0xc04f, 0xc04c, 0xc04d, 0xc01f,
];
const DEVICE_TO_HOST_CLASSES: [u16; 3] = [0x4000, 0x7000, 0xe000];
const PAYLOADS_TRIED: [&[u8]; 5] = [&[], &[0], &[1], &[1, 1], &[1, 1, 0]];
const ALLOWED_GETS: [u16; 9] = [
    ASK_RING,
    ASK_DEVICE_INFO,
    ASK_BATTERY,
    ASK_IN_EAR,
    ASK_NOISE,
    ASK_LOW_LATENCY,
    ASK_FIRMWARE,
    ASK_BASS,
    ASK_PRESET,
];

#[test]
fn every_command_on_the_never_send_list_is_refused_whatever_it_carries() {
    for command in NEVER_SENT_SETS.into_iter().chain(NEVER_SENT_GETS) {
        for payload in PAYLOADS_TRIED {
            assert!(sendable(command, payload).is_err(), "{command:#06x}");
            let frame = frame::encoded(command, FIRST_FSN, payload);
            assert!(frame_never_sent(&frame), "{command:#06x}");
        }
    }
}

#[test]
fn only_the_nine_gets_pass_among_all_commands_sent_empty() {
    for command in 0..=u16::MAX {
        let passes = allowed(command, &[]);
        assert_eq!(passes, ALLOWED_GETS.contains(&command), "{command:#06x}");
    }
}

#[test]
fn nothing_passes_in_a_class_only_the_accessory_sends() {
    for class in DEVICE_TO_HOST_CLASSES {
        for item in 0..=0xff {
            for payload in PAYLOADS_TRIED {
                assert!(!allowed(class | item, payload), "{:#06x}", class | item);
            }
        }
    }
}

#[test]
fn a_get_with_a_payload_is_refused() {
    for command in ALLOWED_GETS {
        assert!(!allowed(command, &[0]), "{command:#06x}");
    }
}

#[test]
fn a_set_passes_only_with_a_payload_of_its_documented_shape() {
    let refused: [(u16, &[u8]); 16] = [
        (SET_RING, &[]),
        (SET_RING, &[2]),
        (SET_RING, &[4, 1]),
        (SET_RING, &[6, 1]),
        (SET_IN_EAR, &[1]),
        (SET_IN_EAR, &[1, 1, 2]),
        (SET_IN_EAR, &[0, 1, 1]),
        (SET_NOISE, &[1, 6, 0]),
        (SET_NOISE, &[1, 0, 0]),
        (SET_NOISE, &[2, 1, 0]),
        (SET_PRESET, &[0, 0]),
        (SET_PRESET, &[8, 0]),
        (SET_LOW_LATENCY, &[0]),
        (SET_BASS, &[1, 0]),
        (SET_BASS, &[1, 5]),
        (SET_BASS, &[1, 12]),
    ];
    for (command, payload) in refused {
        assert!(!allowed(command, payload), "{command:#06x} {payload:?}");
    }
    let passing: [(u16, &[u8]); 9] = [
        (SET_RING, &[1]),
        (SET_RING, &[3, 0]),
        (SET_IN_EAR, &[1, 1, 0]),
        (SET_NOISE, &[1, 7, 0]),
        (SET_PRESET, &[6, 0]),
        (SET_PRESET, &[7, 0]),
        (SET_LOW_LATENCY, &[2]),
        (SET_BASS, &[0, 2]),
        (SET_BASS, &[1, 10]),
    ];
    for (command, payload) in passing {
        assert!(allowed(command, payload), "{command:#06x} {payload:?}");
    }
}

#[test]
fn bytes_are_never_sent_unless_they_are_one_whole_allowed_frame_from_the_host() {
    let ask = bytes(captures::ASK_BATTERY);
    assert!(!frame_never_sent(&ask));
    assert!(!frame_never_sent(&bytes(captures::SET_NOISE_OFF)));
    assert!(frame_never_sent(&[]));
    assert!(frame_never_sent(&ask[..ask.len() - 1]));
    assert!(frame_never_sent(&[ask.clone(), ask].concat()));
    assert!(frame_never_sent(&bytes(captures::ASK_CODEC)));
    assert!(frame_never_sent(&bytes(captures::NOISE_ACK)));
    assert!(frame_never_sent(&bytes(
        captures::HEADPHONE_PRO_BATTERY_PUSH
    )));
}

#[test]
fn the_check_of_the_bytes_ignores_the_fsn_and_still_wants_the_hosts_control_word() {
    for fsn in [0x00, 0x02, 0x14, 0xfc, 0xff] {
        assert!(!frame_never_sent(&frame::encoded(ASK_BATTERY, fsn, &[])));
        assert!(frame_never_sent(&frame::encoded(0xc029, fsn, &[])));
    }
    let counted = bytes(captures::GADGETBRIDGE_SET_ELECTRONIC);
    assert!(!frame_never_sent(&counted));
    for control_low in [0x20, 0x61, 0x40] {
        let mut other = bytes(captures::ASK_BATTERY);
        let crc_at = other.len() - 2;
        other[1] = control_low;
        let crc = frame::crc16(&other[..crc_at]);
        other[crc_at..].copy_from_slice(&crc.to_le_bytes());
        assert!(frame_never_sent(&other), "{control_low:#04x}");
    }
}
