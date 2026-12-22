use super::*;
use crate::captures::BATTERY_PUSH_SE_4;
use crate::captures::BATTERY_READ_REQUEST;
use crate::captures::BATTERY_SE_2;
use crate::captures::BATTERY_SE_2_LEFT_DOCKED;
use crate::captures::BATTERY_SE_4;
use crate::captures::EMPTY_DEVICE_MANAGEMENT_REPLY;
use crate::captures::EMPTY_ON_OPEN;
use crate::captures::EQUALIZER_SE_4;
use crate::captures::LID_CLOSED;
use crate::captures::LOW_LATENCY_OFF;
use crate::captures::LOW_LATENCY_ON_TRUNCATED;
use crate::captures::LOW_LATENCY_SET_ACCEPTED;
use crate::captures::NOISE_ANC_DYNAMIC;
use crate::captures::PROPERTY_WRITE_ACCEPTED;
use crate::captures::SELECT_CUSTOM_PRESET;
use crate::captures::UNKNOWN_PUSH;

const CAPTURED: [&[u8]; 14] = [
    EMPTY_ON_OPEN,
    BATTERY_READ_REQUEST,
    BATTERY_SE_2,
    BATTERY_SE_2_LEFT_DOCKED,
    BATTERY_SE_4,
    BATTERY_PUSH_SE_4,
    LID_CLOSED,
    NOISE_ANC_DYNAMIC,
    EQUALIZER_SE_4,
    SELECT_CUSTOM_PRESET,
    LOW_LATENCY_SET_ACCEPTED,
    PROPERTY_WRITE_ACCEPTED,
    UNKNOWN_PUSH,
    EMPTY_DEVICE_MANAGEMENT_REPLY,
];
const LID: Id = Id::new(0x2b, 0x5f);

fn all_in(chunks: &[&[u8]]) -> Vec<Frame> {
    let mut frames = Frames::default();
    let mut heard = Vec::new();
    for chunk in chunks {
        frames.received(chunk);
        heard.extend(frames.by_ref());
    }
    heard
}

fn ids_in(chunks: &[&[u8]]) -> Vec<Id> {
    all_in(chunks).into_iter().map(|frame| frame.id).collect()
}

fn with_crc(mut bytes: Vec<u8>) -> Vec<u8> {
    let crc = crc16(&bytes);
    bytes.extend_from_slice(&crc.to_be_bytes());
    bytes
}

#[test]
fn every_captured_frame_is_one_whole_frame_with_its_own_id() {
    for capture in CAPTURED {
        let frame = the_only_frame_in(capture).expect("a whole frame");
        assert_eq!(frame.id, Id::new(capture[4], capture[5]), "{capture:02x?}");
        assert_eq!(all_in(&[capture]), [frame], "{capture:02x?}");
    }
}

#[test]
fn the_crc_is_xmodem_over_every_byte_before_it_stored_high_byte_first() {
    assert_eq!(crc16(b"123456789"), 0x31c3);
    assert_eq!(crc16(&BATTERY_READ_REQUEST[..12]), 0xfbb9);
    let tlvs: [(u8, &[u8]); 3] = [(1, &[]), (2, &[]), (3, &[])];
    let worked_example = encoded(Id::new(0x01, 0x08), &tlvs);
    assert_eq!(worked_example, Ok(BATTERY_READ_REQUEST.to_vec()));
}

#[test]
fn a_frame_with_one_wrong_byte_is_dropped() {
    for at in 1..LOW_LATENCY_OFF.len() {
        let mut broken = LOW_LATENCY_OFF.to_vec();
        broken[at] ^= 0x01;
        assert!(all_in(&[&broken]).is_empty(), "byte {at}");
    }
}

#[test]
fn a_frame_split_across_reads_comes_out_once_it_is_whole() {
    for cut in 1..BATTERY_SE_4.len() {
        let (head, tail) = BATTERY_SE_4.split_at(cut);
        assert!(all_in(&[head]).is_empty(), "cut at {cut}");
        assert_eq!(
            all_in(&[head, tail]),
            all_in(&[BATTERY_SE_4]),
            "cut at {cut}"
        );
    }
    let one_by_one: Vec<&[u8]> = BATTERY_SE_4.chunks(1).collect();
    assert_eq!(all_in(&one_by_one).len(), 1);
}

#[test]
fn frames_back_to_back_in_one_read_come_out_in_order() {
    let together = [
        PROPERTY_WRITE_ACCEPTED,
        UNKNOWN_PUSH,
        EMPTY_DEVICE_MANAGEMENT_REPLY,
    ]
    .concat();
    let ids = [
        Id::new(0x01, 0x39),
        Id::new(0x2b, 0x8b),
        Id::new(0x2b, 0x33),
    ];
    assert_eq!(ids_in(&[&together]), ids);
}

#[test]
fn junk_before_a_start_byte_is_skipped() {
    let after_junk = [&[0x00, 0x13][..], LID_CLOSED].concat();
    assert_eq!(ids_in(&[&after_junk]), [LID]);
}

#[test]
fn a_truncated_frame_yields_nothing_and_does_not_take_the_next_one_with_it() {
    assert!(all_in(&[LOW_LATENCY_ON_TRUNCATED]).is_empty());
    assert_eq!(the_only_frame_in(LOW_LATENCY_ON_TRUNCATED), None);
    assert_eq!(ids_in(&[LOW_LATENCY_ON_TRUNCATED, LID_CLOSED]), [LID]);
}

#[test]
fn a_sliced_frame_is_dropped_though_its_crc_is_right() {
    for slice in [0x01, 0x02, 0x03] {
        let sliced = with_crc(vec![0x5a, 0x00, 0x03, slice, 0x01, 0x06]);
        assert_eq!(the_only_frame_in(&sliced), None, "slice {slice}");
        assert_eq!(ids_in(&[&sliced, LID_CLOSED]), [LID], "slice {slice}");
    }
}

#[test]
fn a_body_over_1024_bytes_is_dropped() {
    let mut long = vec![0x5a, 0x04, 0x01, 0x00, 0x2b, 0x5f];
    long.resize(3 + 1025, 0x00);
    let long = with_crc(long);
    assert_eq!(the_only_frame_in(&long), None);
    assert_eq!(ids_in(&[&long, LID_CLOSED]), [LID]);
}

#[test]
fn a_stray_start_byte_announcing_a_long_frame_does_not_hold_back_a_later_whole_one() {
    let after_a_stray = [&[0x5a, 0x03, 0x00][..], LID_CLOSED].concat();
    assert_eq!(ids_in(&[&after_a_stray]), [LID]);
}

#[test]
fn a_tlv_length_of_two_bytes_is_read() {
    let mut bytes = vec![0x5a, 0x00, 0x86, 0x00, 0x01, 0x07, 0x07, 0x81, 0x00];
    bytes.resize(bytes.len() + 128, b'a');
    let frame = the_only_frame_in(&with_crc(bytes)).expect("a whole frame");
    assert_eq!(frame.value(0x07), Some(&[b'a'; 128][..]));
}

#[test]
fn a_tlv_longer_than_its_frame_drops_the_frame() {
    let short = with_crc(vec![0x5a, 0x00, 0x06, 0x00, 0x2b, 0x6c, 0x02, 0x02, 0x01]);
    assert_eq!(the_only_frame_in(&short), None);
}

#[test]
fn a_value_of_128_bytes_or_more_is_not_encoded() {
    let id = Id::new(0x2b, 0x49);
    assert!(encoded(id, &[(1, &[0; 127])]).is_ok());
    assert_eq!(encoded(id, &[(1, &[0; 128])]), Err(TooLong(128)));
}

#[test]
fn the_only_frame_in_refuses_bytes_before_or_after_it() {
    let trailing = [LID_CLOSED, &[0x00]].concat();
    let leading = [&[0x00][..], LID_CLOSED].concat();
    let twice = [LID_CLOSED, LID_CLOSED].concat();
    assert!(the_only_frame_in(LID_CLOSED).is_some());
    for bytes in [&trailing, &leading, &twice] {
        assert_eq!(the_only_frame_in(bytes), None, "{bytes:02x?}");
    }
    assert_eq!(the_only_frame_in(&[]), None);
}
