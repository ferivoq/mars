use mars_ext_accessory::Deframer;

const START: u8 = 0xfd;
const END: u8 = 0xdd;
const LENGTH_BITS: u16 = 0x03ff;
const FRAGMENT_BIT: u16 = 0x2000;
const HEADER_BYTES: usize = 3;
const ID_BYTES: usize = 1;
const CRC_BYTES: usize = 2;
const END_BYTES: usize = 1;
const CRC_POLYNOMIAL: u16 = 0x1021;
const CRC_TOP_BIT: u16 = 0x8000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub id: u8,
    pub payload: Vec<u8>,
}

#[must_use]
pub(super) fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..u8::BITS {
            crc = if crc & CRC_TOP_BIT == 0 {
                crc << 1
            } else {
                (crc << 1) ^ CRC_POLYNOMIAL
            };
        }
    }
    crc
}

#[must_use]
pub(super) fn encoded(id: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(ID_BYTES + payload.len() + CRC_BYTES)
        .ok()
        .filter(|length| *length <= LENGTH_BITS)
        .expect("a frame's id, payload and crc fit the header's ten length bits");
    let mut frame = Vec::with_capacity(HEADER_BYTES + usize::from(length) + END_BYTES);
    frame.push(START);
    frame.extend_from_slice(&length.to_le_bytes());
    frame.push(id);
    frame.extend_from_slice(payload);
    let crc = crc16(&frame[HEADER_BYTES..]);
    frame.extend_from_slice(&crc.to_le_bytes());
    frame.push(END);
    frame
}

#[derive(Default)]
pub(super) struct Frames {
    unread: Vec<u8>,
    in_fragments: bool,
}

impl Frames {
    pub(super) fn received(&mut self, bytes: &[u8]) {
        self.unread.extend_from_slice(bytes);
    }

    fn whole_after_the_first_start(&self) -> Option<Whole> {
        let mut later_starts = (1..self.unread.len()).filter(|&at| self.unread[at] == START);
        later_starts.find_map(|at| match Start::of(&self.unread[at..]) {
            Start::Whole(whole) => Some(Whole {
                end: at + whole.end,
                ..whole
            }),
            Start::Broken | Start::Unfinished => None,
        })
    }
}

impl Deframer for Frames {
    fn received(&mut self, bytes: &[u8]) {
        Frames::received(self, bytes);
    }
}

impl Iterator for Frames {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        loop {
            let before_start = self
                .unread
                .iter()
                .position(|&byte| byte == START)
                .unwrap_or(self.unread.len());
            self.unread.drain(..before_start);
            let whole = match Start::of(&self.unread) {
                Start::Whole(whole) => whole,
                Start::Broken => {
                    self.unread.drain(..1);
                    continue;
                }
                Start::Unfinished => self.whole_after_the_first_start()?,
            };
            self.unread.drain(..whole.end);
            let of_fragments = whole.is_fragment || self.in_fragments;
            self.in_fragments = whole.is_fragment;
            if !of_fragments {
                return Some(whole.frame);
            }
        }
    }
}

struct Whole {
    frame: Frame,
    is_fragment: bool,
    end: usize,
}

enum Start {
    Whole(Whole),
    Broken,
    Unfinished,
}

impl Start {
    fn of(from_start: &[u8]) -> Start {
        let (Some(&low), Some(&high)) = (from_start.get(1), from_start.get(2)) else {
            return Start::Unfinished;
        };
        let header = u16::from_le_bytes([low, high]);
        let last_at = HEADER_BYTES + usize::from(header & LENGTH_BITS);
        let Some(&last) = from_start.get(last_at) else {
            return Start::Unfinished;
        };
        match checked(&from_start[HEADER_BYTES..last_at], last) {
            Some(frame) => Start::Whole(Whole {
                frame,
                is_fragment: header & FRAGMENT_BIT != 0,
                end: last_at + 1,
            }),
            None => Start::Broken,
        }
    }
}

fn checked(message_and_crc: &[u8], last: u8) -> Option<Frame> {
    let crc_at = message_and_crc.len().checked_sub(CRC_BYTES)?;
    let (message, crc) = message_and_crc.split_at(crc_at);
    let (&id, payload) = message.split_first()?;
    let crc = u16::from_le_bytes(crc.try_into().ok()?);
    (last == END && crc == crc16(message)).then(|| Frame {
        id,
        payload: payload.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::captures::BUDS_FE_EXTENDED_STATUS;
    use crate::captures::BUDS2_EXTENDED_STATUS;
    use crate::captures::BUDS2_PRO_EXTENDED_STATUS;
    use crate::captures::BUDS4_PRO_EXTENDED_STATUS;

    const EXTENDED_STATUS: u8 = 0x61;
    const READ_BYTES: usize = 1024;
    const LONGEST_FRAME_BYTES: usize = 1027;

    fn frames_in(reads: &[&[u8]]) -> Vec<Frame> {
        let mut frames = Frames::default();
        let mut found = Vec::new();
        for read in reads {
            frames.received(read);
            found.extend(frames.by_ref());
        }
        found
    }

    #[test]
    fn the_crc_is_crc16_xmodem() {
        assert_eq!(crc16(b"123456789"), 0x31c3);
        assert_eq!(crc16(&[]), 0);
    }

    #[test]
    fn the_captured_buds4_pro_frame_ends_with_the_crc_of_its_id_and_payload_low_byte_first() {
        let frame = BUDS4_PRO_EXTENDED_STATUS;
        let id_and_payload = &frame[3..66];
        assert_eq!(crc16(id_and_payload), 0x2538);
        assert_eq!(frame[66..68], [0x38, 0x25]);
    }

    #[test]
    fn each_captured_frame_decodes_to_its_id_and_whole_payload() {
        let captures = [
            (BUDS4_PRO_EXTENDED_STATUS, 62),
            (BUDS2_PRO_EXTENDED_STATUS, 46),
            (BUDS2_EXTENDED_STATUS, 37),
            (BUDS_FE_EXTENDED_STATUS, 46),
        ];
        for (capture, payload_bytes) in captures {
            let frames = frames_in(&[capture]);
            assert_eq!(frames.len(), 1);
            assert_eq!(frames[0].id, EXTENDED_STATUS);
            assert_eq!(frames[0].payload.len(), payload_bytes);
            assert_eq!(frames[0].payload, capture[4..capture.len() - 3]);
        }
    }

    #[test]
    fn encoding_a_captured_payload_gives_the_captured_frame() {
        let capture = BUDS2_PRO_EXTENDED_STATUS;
        let payload = &capture[4..capture.len() - 3];
        assert_eq!(encoded(EXTENDED_STATUS, payload), capture);
    }

    #[test]
    fn a_frame_without_a_payload_is_seven_bytes() {
        assert_eq!(
            encoded(0xa0, &[]),
            [0xfd, 0x03, 0x00, 0xa0, 0xea, 0xb5, 0xdd]
        );
    }

    #[test]
    fn a_frame_split_across_reads_comes_out_once_it_is_whole() {
        let (first, rest) = BUDS4_PRO_EXTENDED_STATUS.split_at(2);
        let (second, third) = rest.split_at(40);
        let mut frames = Frames::default();
        frames.received(first);
        assert_eq!(frames.next(), None);
        frames.received(second);
        assert_eq!(frames.next(), None);
        frames.received(third);
        assert_eq!(frames.next().map(|frame| frame.payload.len()), Some(62));
        assert_eq!(frames.next(), None);
    }

    #[test]
    fn frames_in_one_read_come_out_in_order_past_the_bytes_between_them() {
        let mut read = vec![0x00, 0xdd, 0x17];
        read.extend_from_slice(BUDS2_EXTENDED_STATUS);
        read.extend_from_slice(&[0x42, 0x42]);
        read.extend_from_slice(BUDS_FE_EXTENDED_STATUS);
        let lengths: Vec<usize> = frames_in(&[read.as_slice()])
            .iter()
            .map(|frame| frame.payload.len())
            .collect();
        assert_eq!(lengths, [37, 46]);
    }

    #[test]
    fn a_frame_with_a_wrong_crc_or_end_is_dropped_and_the_next_one_still_read() {
        let mut wrong_crc = BUDS4_PRO_EXTENDED_STATUS.to_vec();
        wrong_crc[6] ^= 0x01;
        let mut wrong_end = BUDS4_PRO_EXTENDED_STATUS.to_vec();
        wrong_end[68] = 0x00;
        for broken in [wrong_crc, wrong_end] {
            let frames = frames_in(&[broken.as_slice(), BUDS2_EXTENDED_STATUS]);
            assert_eq!(frames.len(), 1);
            assert_eq!(frames[0].payload.len(), 37);
        }
    }

    #[test]
    fn a_start_byte_that_announces_a_long_frame_does_not_hold_back_a_whole_one_after_it() {
        let stray_start = [START, 0xff, 0x03, 0x00];
        let mut frames = Frames::default();
        frames.received(&stray_start);
        frames.received(BUDS2_EXTENDED_STATUS);
        assert_eq!(frames.next().map(|frame| frame.payload.len()), Some(37));
        assert_eq!(frames.next(), None);
        frames.received(BUDS_FE_EXTENDED_STATUS);
        assert_eq!(frames.next().map(|frame| frame.payload.len()), Some(46));
    }

    #[test]
    fn a_broken_frame_with_a_start_byte_inside_gives_way_to_the_frame_after_it() {
        let mut broken = BUDS4_PRO_EXTENDED_STATUS.to_vec();
        broken[4] = START;
        broken[5] = 0xff;
        broken[6] = 0x03;
        let frames = frames_in(&[broken.as_slice(), BUDS2_EXTENDED_STATUS]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].payload.len(), 37);
    }

    #[test]
    fn a_frame_that_never_ends_keeps_no_more_than_the_longest_frame_unread() {
        let mut frames = Frames::default();
        let mut read = vec![0x11; READ_BYTES];
        read[..HEADER_BYTES].copy_from_slice(&[START, 0xff, 0x03]);
        for _ in 0..4 {
            frames.received(&read);
            assert_eq!(frames.next(), None);
            assert!(frames.unread.len() <= LONGEST_FRAME_BYTES);
        }
    }

    #[test]
    fn a_fragmented_message_is_dropped_whole_with_the_piece_that_ends_it() {
        let capture = BUDS4_PRO_EXTENDED_STATUS;
        let payload = &capture[4..capture.len() - 3];
        let mut fragment = encoded(EXTENDED_STATUS, &payload[..20]);
        fragment[2] |= FRAGMENT_BIT.to_le_bytes()[1];
        let closing_piece = encoded(EXTENDED_STATUS, &payload[40..]);
        let reads = [
            fragment.as_slice(),
            fragment.as_slice(),
            closing_piece.as_slice(),
            BUDS2_EXTENDED_STATUS,
            BUDS_FE_EXTENDED_STATUS,
        ];
        let lengths: Vec<usize> = frames_in(&reads)
            .iter()
            .map(|frame| frame.payload.len())
            .collect();
        assert_eq!(lengths, [37, 46]);
    }

    #[test]
    fn a_fragment_run_cut_across_reads_still_takes_its_closing_piece_with_it() {
        let mut fragment = encoded(EXTENDED_STATUS, &[1, 2, 3]);
        fragment[2] |= FRAGMENT_BIT.to_le_bytes()[1];
        let closing_piece = encoded(EXTENDED_STATUS, &[4, 5]);
        let mut frames = Frames::default();
        frames.received(&fragment);
        assert_eq!(frames.next(), None);
        frames.received(&closing_piece);
        assert_eq!(frames.next(), None);
        frames.received(BUDS2_EXTENDED_STATUS);
        assert_eq!(frames.next().map(|frame| frame.payload.len()), Some(37));
    }
}
