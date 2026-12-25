use super::*;
use crate::captures::*;

const ONE: Kind = Kind::Data(Table::One);

fn frames_in(bytes: &[u8]) -> Vec<Frame> {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.collect()
}

fn frame(kind: Kind, seq: u8, payload: &[u8]) -> Frame {
    Frame {
        kind,
        seq,
        payload: payload.to_vec(),
    }
}

#[test]
fn every_captured_frame_of_the_wh_1000xm3_deframes_to_its_kind_seq_and_payload() {
    let captured: [(&[u8], Kind, u8, &[u8]); 8] = [
        (XM3_PROTOCOL_FRAME, ONE, 0, &[0x01, 0x00, 0x40, 0x10]),
        (XM3_MODEL_FRAME, ONE, 0, b"\x05\x01\x0aWH-1000XM3"),
        (XM3_FIRMWARE_FRAME, ONE, 1, b"\x05\x02\x054.5.2"),
        (XM3_SERIES_FRAME, ONE, 0, &[0x05, 0x03, 0x30, 0x01]),
        (
            XM3_EQ_FRAME,
            ONE,
            1,
            &[0x57, 0x01, 0, 6, 10, 10, 10, 10, 10, 10],
        ),
        (XM3_NOISE_FRAME, ONE, 0, &[0x67, 0x02, 1, 2, 2, 1, 0, 0]),
        (XM3_NOISE_OFF_FRAME, ONE, 1, &[0x69, 0x02, 0, 2, 2, 1, 0, 0]),
        (XM3_BATTERY_FRAME, ONE, 1, &[0x11, 0x00, 0x64, 0x00]),
    ];
    for (bytes, kind, seq, payload) in captured {
        assert_eq!(
            frames_in(bytes),
            [frame(kind, seq, payload)],
            "{bytes:02x?}"
        );
    }
}

#[test]
fn the_long_captured_lists_deframe_whole() {
    let captured = [
        (XM3_FUNCTIONS_FRAME, 1, 0x16, [0x07, 0x00, 0x13]),
        (XM3_EQ_OFFER_FRAME, 0, 0x1d, [0x51, 0x01, 0x06]),
        (LINKBUDS_CLIP_EQ_OFFER_FRAME, 0, 0x15, [0x51, 0x00, 0x0a]),
        (LINKBUDS_CLIP_EQ_SOFT_FRAME, 0, 0x0e, [0x59, 0x00, 0x33]),
    ];
    for (bytes, seq, length, starts) in captured {
        let heard = frames_in(bytes);
        assert_eq!(heard.len(), 1, "{bytes:02x?}");
        assert_eq!((heard[0].kind, heard[0].seq), (ONE, seq));
        assert_eq!(heard[0].payload.len(), length);
        assert!(heard[0].payload.starts_with(&starts));
    }
}

#[test]
fn an_escaped_byte_inside_a_capture_is_read_as_the_byte_it_stands_for() {
    let heard = frames_in(XM3_EQ_BANDS_INFO_FRAME);
    let payload = &heard[0].payload;
    assert_eq!(payload.len(), 0x15);
    assert!(payload.ends_with(&[0x01, 0x3e, 0x80]));
    assert_eq!(encoded(ONE, 0, payload), XM3_EQ_BANDS_INFO_FRAME);
}

#[test]
fn the_checksum_is_the_sum_of_the_unescaped_type_seq_length_and_payload() {
    let summed = [0x0c, 0x00, 0x00, 0x00, 0x00, 0x04, 0x01, 0x00, 0x40, 0x10];
    assert_eq!(checksum(&summed), 0x61);
}

#[test]
fn the_real_ack_frames_are_an_empty_payload_of_the_ack_type() {
    assert_eq!(encoded(Kind::Ack, 1, &[]), XM3_ACK_OF_SEQ_ZERO_FRAME);
    assert_eq!(encoded(Kind::Ack, 0, &[]), XM3_ACK_OF_SEQ_ONE_FRAME);
    assert_eq!(
        frames_in(XM3_ACK_OF_SEQ_ZERO_FRAME),
        [frame(Kind::Ack, 1, &[])]
    );
    assert_eq!(
        frames_in(XM3_ACK_OF_SEQ_ONE_FRAME),
        [frame(Kind::Ack, 0, &[])]
    );
}

#[test]
fn an_encoded_frame_deframes_to_what_was_encoded() {
    let payloads: [&[u8]; 3] = [&[], &[0x3c, 0x3d, 0x3e], &[0x00, 0xff, 0x2c, 0x2d, 0x2e]];
    for kind in [Kind::Ack, ONE, Kind::Data(Table::Two)] {
        for seq in [0, 1] {
            for payload in payloads {
                let bytes = encoded(kind, seq, payload);
                assert_eq!(frames_in(&bytes), [frame(kind, seq, payload)]);
            }
        }
    }
}

#[test]
fn a_marker_byte_in_the_payload_or_the_checksum_is_escaped() {
    let payload = encoded(ONE, 0, &[0x3c, 0x3d, 0x3e]);
    let inside = &payload[1..payload.len() - 1];
    assert!(!inside.contains(&0x3c));
    assert!(!inside.contains(&0x3e));
    let sums = [(0x2f, 0x2c), (0x30, 0x2d), (0x31, 0x2e)];
    for (byte, escaped) in sums {
        let bytes = encoded(ONE, 0, &[byte]);
        let expected = [0x3e, 0x0c, 0, 0, 0, 0, 1, byte, 0x3d, escaped, 0x3c];
        assert_eq!(bytes, expected);
        assert_eq!(frames_in(&bytes), [frame(ONE, 0, &[byte])]);
    }
}

#[test]
fn a_frame_split_across_reads_is_held_until_it_is_whole() {
    for split in 1..XM3_EQ_BANDS_INFO_FRAME.len() {
        let mut frames = Frames::default();
        frames.received(&XM3_EQ_BANDS_INFO_FRAME[..split]);
        assert_eq!(frames.next(), None, "split at {split}");
        frames.received(&XM3_EQ_BANDS_INFO_FRAME[split..]);
        assert!(frames.next().is_some(), "split at {split}");
        assert_eq!(frames.next(), None);
    }
}

#[test]
fn two_frames_in_one_read_are_both_heard() {
    let mut bytes = XM3_BATTERY_FRAME.to_vec();
    bytes.extend_from_slice(XM3_ACK_OF_SEQ_ZERO_FRAME);
    let kinds: Vec<Kind> = frames_in(&bytes).iter().map(|frame| frame.kind).collect();
    assert_eq!(kinds, [ONE, Kind::Ack]);
}

#[test]
fn bytes_before_a_frame_and_a_frame_cut_short_by_a_new_one_are_skipped() {
    let mut bytes = vec![0x00, 0x3c, 0xff];
    bytes.extend_from_slice(&XM3_BATTERY_FRAME[..5]);
    bytes.extend_from_slice(XM3_PROTOCOL_FRAME);
    assert_eq!(frames_in(&bytes), frames_in(XM3_PROTOCOL_FRAME));
}

#[test]
fn a_frame_that_is_not_sound_is_dropped_and_the_next_one_heard() {
    let mut wrong_sum = XM3_PROTOCOL_FRAME.to_vec();
    wrong_sum[11] = 0x62;
    let unsound: [Vec<u8>; 5] = [
        wrong_sum,
        vec![0x3e, 0x0c, 0x00, 0, 0, 0, 3, 0x00, 0x00, 0x0f, 0x3c],
        encoded(ONE, 2, &[0x00, 0x00]),
        vec![0x3e, 0x02, 0x00, 0, 0, 0, 2, 0x00, 0x00, 0x04, 0x3c],
        vec![0x3e, 0x0c, 0x3d, 0x3c],
    ];
    for bytes in unsound {
        assert_eq!(frames_in(&bytes), [], "{bytes:02x?}");
        let mut both = bytes.clone();
        both.extend_from_slice(XM3_BATTERY_FRAME);
        assert_eq!(
            frames_in(&both),
            frames_in(XM3_BATTERY_FRAME),
            "{bytes:02x?}"
        );
    }
}
