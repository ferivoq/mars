use super::*;

const STATE_REQUEST: [u8; 10] = [0x08, 0xee, 0x00, 0x00, 0x00, 0x01, 0x01, 0x0a, 0x00, 0x02];
const MODES_PUSH: [u8; 14] = [
    0x09, 0xff, 0x00, 0x00, 0x01, 0x06, 0x01, 0x0e, 0x00, 0x02, 0x02, 0x01, 0x00, 0x23,
];
const MODES_SET: [u8; 14] = [
    0x08, 0xee, 0x00, 0x00, 0x00, 0x06, 0x81, 0x0e, 0x00, 0x02, 0x00, 0x01, 0x00, 0x8e,
];
const LEVELS_PUSH: [u8; 12] = [
    0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x03, 0x0c, 0x00, 0x03, 0x04, 0x20,
];

fn decoded(bytes: &[u8]) -> Vec<Frame> {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.collect()
}

fn levels_push() -> Frame {
    Frame {
        command: [0x01, 0x03],
        body: vec![0x03, 0x04],
    }
}

fn header(length: u16) -> Vec<u8> {
    let mut header = FROM_DEVICE.to_vec();
    header.extend_from_slice(&[0x01, 0x03]);
    header.extend_from_slice(&length.to_le_bytes());
    header
}

#[test]
fn the_checksum_is_the_wrapping_sum_of_every_byte_before_it() {
    let vectors: [&[u8]; 3] = [&MODES_PUSH, &MODES_SET, &LEVELS_PUSH];
    for vector in vectors {
        let (sum, summed) = vector.split_last().unwrap();
        assert_eq!(checksum(summed), *sum);
    }
}

#[test]
fn an_empty_state_request_is_built_with_the_to_device_prefix() {
    assert_eq!(to_device([0x01, 0x01], &[]), STATE_REQUEST);
}

#[test]
fn a_frame_split_across_reads_is_put_together() {
    for at in 1..LEVELS_PUSH.len() {
        let mut frames = Frames::default();
        frames.received(&LEVELS_PUSH[..at]);
        assert_eq!(frames.next(), None);
        frames.received(&LEVELS_PUSH[at..]);
        assert_eq!(frames.next(), Some(levels_push()));
        assert_eq!(frames.next(), None);
    }
}

#[test]
fn two_frames_in_one_read_come_out_in_order() {
    let bytes = [LEVELS_PUSH.as_slice(), MODES_PUSH.as_slice()].concat();
    let commands: Vec<Command> = decoded(&bytes).iter().map(|frame| frame.command).collect();
    assert_eq!(commands, [[0x01, 0x03], [0x06, 0x01]]);
}

#[test]
fn garbage_before_a_frame_is_skipped() {
    let bytes = [[0x00, 0x09, 0x13, 0xff].as_slice(), LEVELS_PUSH.as_slice()].concat();
    assert_eq!(decoded(&bytes), [levels_push()]);
}

#[test]
fn a_bad_checksum_drops_one_byte_so_a_frame_starting_inside_is_found() {
    let mut outer = from_device([0x01, 0x01], &LEVELS_PUSH);
    let sum = outer.last_mut().unwrap();
    *sum = sum.wrapping_add(1);
    assert_eq!(decoded(&outer), [levels_push()]);
}

#[test]
fn an_unfinished_start_does_not_hold_back_a_later_whole_frame() {
    let bytes = [header(100), LEVELS_PUSH.to_vec()].concat();
    assert_eq!(decoded(&bytes), [levels_push()]);
}

#[test]
fn a_length_under_ten_or_over_the_longest_frame_is_broken() {
    for length in [0, 9, 1025, u16::MAX] {
        let start = Start::of(FROM_DEVICE, &header(length));
        assert!(matches!(start, Start::Broken), "{length}");
    }
    for length in [10, 1024] {
        let start = Start::of(FROM_DEVICE, &header(length));
        assert!(matches!(start, Start::Unfinished), "{length}");
    }
}

#[test]
fn one_whole_to_device_frame_is_read_back() {
    let frame = Frame {
        command: [0x06, 0x81],
        body: vec![0x02, 0x00, 0x01, 0x00],
    };
    assert_eq!(sole_to_device(&MODES_SET), Some(frame));
}

#[test]
fn anything_but_one_whole_to_device_frame_is_not_read_back() {
    let two = [STATE_REQUEST, STATE_REQUEST].concat();
    let trailing = [STATE_REQUEST.as_slice(), &[0x00]].concat();
    let truncated = &STATE_REQUEST[..STATE_REQUEST.len() - 1];
    let refused: [&[u8]; 5] = [&MODES_PUSH, &two, truncated, &trailing, &[]];
    for bytes in refused {
        assert_eq!(sole_to_device(bytes), None, "{bytes:02x?}");
    }
}
