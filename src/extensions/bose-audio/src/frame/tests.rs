use super::*;
use crate::captures;
use crate::captures::bytes;

const MODE_TABLE_FRAMES: usize = 12;

fn all_in(hex: &str) -> Vec<Message> {
    let mut frames = Frames::default();
    frames.received(&bytes(hex));
    frames.collect()
}

#[test]
fn a_captured_status_splits_into_address_operator_and_payload() {
    let version = Frame {
        address: Address::VERSION,
        operator: Operator::Status,
        payload: b"1.1.0".to_vec(),
    };
    assert_eq!(all_in(captures::QC45_VERSION), [Message::Frame(version)]);
}

#[test]
fn the_captured_mode_table_read_is_twelve_frames_that_end_with_its_result() {
    let frames = captures::frames_in(captures::QC45_MODE_TABLE);
    assert_eq!(frames.len(), MODE_TABLE_FRAMES);
    let configs = frames.iter().filter(|frame| {
        frame.address == Address::MODE_CONFIG && frame.operator == Operator::Status
    });
    assert_eq!(configs.count(), 4);
    let last = frames.last().expect("a last frame");
    assert_eq!(last.address, Address::ALL_MODES);
    assert_eq!(last.operator, Operator::Result);
    assert!(last.payload.is_empty());
}

#[test]
fn a_frame_split_across_reads_is_held_until_its_last_byte() {
    let whole = bytes(captures::QC45_BATTERY);
    let (last, before) = whole.split_last().expect("some bytes");
    let mut frames = Frames::default();
    for byte in before {
        frames.received(&[*byte]);
        assert_eq!(frames.next(), None);
    }
    frames.received(&[*last]);
    let Some(Message::Frame(battery)) = frames.next() else {
        panic!("no whole frame");
    };
    assert_eq!(battery.payload, [0x64, 0xff, 0xff, 0x00]);
    assert_eq!(frames.next(), None);
}

#[test]
fn the_two_frames_a_qc35_sends_unasked_are_read_as_frames() {
    let frames = captures::frames_in(captures::QC35_UNASKED);
    let heard: Vec<(Address, Operator)> = frames
        .iter()
        .map(|frame| (frame.address, frame.operator))
        .collect();
    let unasked = [
        (Address::at(5, 1), Operator::Status),
        (Address::at(4, 2), Operator::Result),
    ];
    assert_eq!(heard, unasked);
}

#[test]
fn the_beacon_a_block_above_31_and_an_unknown_operator_are_not_bmap() {
    for hex in [captures::BEACON, "20 00 03 00", "01 05 08 00"] {
        assert_eq!(all_in(hex).first(), Some(&Message::NotBmap), "{hex}");
    }
}

#[test]
fn a_frame_is_written_as_block_function_operator_length_and_payload() {
    let written = encoded(Address::CNC, Operator::SetGet, &[4, 1]);
    assert_eq!(written, Some(bytes("01 05 02 02 04 01")));
    assert_eq!(encoded(Address::CNC, Operator::SetGet, &[0; 256]), None);
}
