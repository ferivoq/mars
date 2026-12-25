use super::*;
use crate::captures;
use crate::captures::bytes;

const CRC_CHECK_INPUT: &[u8] = b"123456789";
const CRC_CHECK_VALUE: u16 = 0x4b37;
const EVERY_CAPTURE: [&str; 20] = [
    captures::ASK_DEVICE_INFO,
    captures::ASK_CODEC,
    captures::EAR3_BATTERY_BUDS,
    captures::EAR3_BATTERY_ALL,
    captures::EAR3_BATTERY_RIGHT,
    captures::EAR3_BATTERY_PUSH,
    captures::CMF_BUDS2_BATTERY_PUSH,
    captures::HEADPHONE_PRO_BATTERY,
    captures::HEADPHONE_PRO_BATTERY_PUSH,
    captures::HEADPHONE_PRO_UNKNOWN,
    captures::NOISE_TRANSPARENCY_LAST_ADAPTIVE,
    captures::EAR3_NOISE_PUSH_OFF,
    captures::CMF_BUDS2_NOISE_PUSH_ADAPTIVE,
    captures::NOISE_ACK,
    captures::EAR3_LATENCY_ACK,
    captures::CMF_BUDS2_LATENCY_ACK,
    captures::CMF_BUDS2_LATENCY_UNASKED,
    captures::CODEC_FLAG,
    captures::EAR3_CASE_EVENT,
    captures::BUILT_DEVICE_INFO,
];

fn frames_in(reads: &[&[u8]]) -> Vec<Frame> {
    let mut frames = Frames::default();
    let mut heard = Vec::new();
    for read in reads {
        frames.received(read);
        heard.extend(frames.by_ref());
    }
    heard
}

#[test]
fn the_checksum_is_crc16_modbus() {
    assert_eq!(crc16(CRC_CHECK_INPUT), CRC_CHECK_VALUE);
}

#[test]
fn every_captured_frame_is_one_whole_frame() {
    for capture in EVERY_CAPTURE {
        assert!(the_one_frame_in(&bytes(capture)).is_some(), "{capture}");
    }
}

#[test]
fn a_captured_answer_splits_into_control_command_fsn_and_payload() {
    let frame = the_one_frame_in(&bytes(captures::EAR3_BATTERY_BUDS)).expect("a whole frame");
    let payload = vec![0x02, 0x02, 0x3c, 0x03, 0x3c];
    let expected = Frame {
        control: 0x0160,
        command: 0x4007,
        fsn: 0x01,
        payload,
    };
    assert_eq!(frame, expected);
}

#[test]
fn a_push_without_the_crc_bit_ends_at_its_payload() {
    let push = bytes(captures::HEADPHONE_PRO_BATTERY_PUSH);
    let frame = the_one_frame_in(&push).expect("a whole frame");
    assert_eq!(frame.control, 0x0300);
    assert_eq!(frame.command, 0xe001);
    assert_eq!(frame.payload, [0x01, 0x06, 0x0f]);
}

#[test]
fn an_encoded_get_is_the_captured_frame() {
    assert_eq!(
        encoded(0xc006, FIRST_FSN, &[]),
        bytes(captures::ASK_DEVICE_INFO)
    );
    assert_eq!(encoded(0xc029, FIRST_FSN, &[]), bytes(captures::ASK_CODEC));
}

#[test]
fn an_encoded_set_matches_gadgetbridges_test_frames_under_their_fsn() {
    let electronic = encoded(0xf01d, 0x14, &[0x02, 0x00]);
    assert_eq!(electronic, bytes(captures::GADGETBRIDGE_SET_ELECTRONIC));
    let bass = encoded(0xf051, 0x70, &[0x01, 0x04]);
    assert_eq!(bass, bytes(captures::GADGETBRIDGE_SET_BASS_ON));
}

#[test]
fn a_frame_is_found_at_every_split_of_two_reads() {
    let mut stream = bytes(captures::EAR3_BATTERY_ALL);
    stream.extend(bytes(captures::HEADPHONE_PRO_BATTERY_PUSH));
    stream.extend(bytes(captures::EAR3_NOISE_PUSH_OFF));
    let whole = frames_in(&[&stream]);
    assert_eq!(whole.len(), 3);
    for split in 0..=stream.len() {
        let (first, second) = stream.split_at(split);
        assert_eq!(frames_in(&[first, second]), whole, "split at {split}");
    }
}

#[test]
fn a_frame_with_a_wrong_crc_is_dropped_and_the_next_one_is_still_found() {
    let mut stream = bytes(captures::NOISE_HIGH);
    let last = stream.len() - 1;
    stream[last] ^= 0xff;
    stream.extend([0x00, 0x7f]);
    stream.extend(bytes(captures::LATENCY_ON));
    let heard = frames_in(&[&stream]);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].command, 0x4041);
}

#[test]
fn a_start_that_announces_more_than_the_longest_payload_is_skipped() {
    let mut stream = vec![0x55, 0x60, 0x01, 0x06, 0x40, 0x01, 0x10, 0x01];
    stream.extend(bytes(captures::LATENCY_OFF));
    let heard = frames_in(&[&stream]);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].payload, [0x02]);
}

#[test]
fn bytes_that_are_no_single_whole_frame_are_not_one_frame() {
    let ask = bytes(captures::ASK_BATTERY);
    let twice = [ask.clone(), ask.clone()].concat();
    assert!(the_one_frame_in(&twice).is_none());
    assert!(the_one_frame_in(&ask[..ask.len() - 1]).is_none());
    assert!(the_one_frame_in(&[]).is_none());
    assert!(the_one_frame_in(&[&[0x00][..], &ask[..]].concat()).is_none());
}

#[test]
fn the_fsn_counts_from_one_to_the_last_value_both_references_send_and_starts_over() {
    assert_eq!(fsn_after(0), FIRST_FSN);
    assert_eq!(fsn_after(FIRST_FSN), 2);
    assert_eq!(fsn_after(0xfb), LAST_FSN);
    assert_eq!(fsn_after(LAST_FSN), FIRST_FSN);
    let mut fsn = 0;
    for _ in 0..=usize::from(u8::MAX) {
        fsn = fsn_after(fsn);
        assert!((FIRST_FSN..=LAST_FSN).contains(&fsn), "{fsn:#04x}");
    }
}

#[test]
fn a_frame_is_ok_only_with_no_result_code_in_its_control_word() {
    let ok = the_one_frame_in(&bytes(captures::HEADPHONE_PRO_BATTERY_PUSH)).expect("a whole frame");
    assert!(ok.is_ok());
    for code in [0x01, 0x05, 0x1f] {
        let refused = Frame {
            control: 0x0160 | code,
            ..ok.clone()
        };
        assert!(!refused.is_ok(), "{code:#04x}");
    }
}
