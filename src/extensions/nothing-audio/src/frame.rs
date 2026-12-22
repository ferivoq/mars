use mars_ext_accessory::Deframer;

pub(super) const HOST_CONTROL: u16 = 0x0160;
pub(super) const FIRST_FSN: u8 = 0x01;

const LAST_FSN: u8 = 0xfc;
const RESULT_CODE_BITS: u16 = 0x001f;
const START: u8 = 0x55;
const CRC_FOLLOWS_BIT: u16 = 0x0020;
const HEADER_BYTES: usize = 8;
const CRC_BYTES: usize = 2;
const PAYLOAD_BYTES_AT_MOST: usize = 4096;
const CRC_START: u16 = 0xffff;
const CRC_POLYNOMIAL_REFLECTED: u16 = 0xa001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub control: u16,
    pub command: u16,
    pub fsn: u8,
    pub payload: Vec<u8>,
}

impl Frame {
    #[must_use]
    pub(super) fn is_ok(&self) -> bool {
        self.control & RESULT_CODE_BITS == 0
    }
}

#[must_use]
pub(super) fn fsn_after(fsn: u8) -> u8 {
    if (FIRST_FSN..LAST_FSN).contains(&fsn) {
        fsn + 1
    } else {
        FIRST_FSN
    }
}

#[must_use]
pub(super) fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = CRC_START;
    for &byte in bytes {
        crc ^= u16::from(byte);
        for _ in 0..u8::BITS {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ CRC_POLYNOMIAL_REFLECTED
            };
        }
    }
    crc
}

#[must_use]
pub(super) fn encoded(command: u16, fsn: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(payload.len())
        .ok()
        .filter(|length| usize::from(*length) <= PAYLOAD_BYTES_AT_MOST)
        .expect("a payload built here is a few bytes long");
    let mut frame = Vec::with_capacity(HEADER_BYTES + payload.len() + CRC_BYTES);
    frame.push(START);
    frame.extend_from_slice(&HOST_CONTROL.to_le_bytes());
    frame.extend_from_slice(&command.to_le_bytes());
    frame.extend_from_slice(&length.to_le_bytes());
    frame.push(fsn);
    frame.extend_from_slice(payload);
    let crc = crc16(&frame);
    frame.extend_from_slice(&crc.to_le_bytes());
    frame
}

#[must_use]
pub(super) fn the_one_frame_in(bytes: &[u8]) -> Option<Frame> {
    match Start::of(bytes) {
        Start::Whole { frame, end } if end == bytes.len() => Some(frame),
        Start::Whole { .. } | Start::Broken | Start::Unfinished => None,
    }
}

#[derive(Default)]
pub(super) struct Frames {
    unread: Vec<u8>,
}

impl Frames {
    pub(super) fn received(&mut self, bytes: &[u8]) {
        self.unread.extend_from_slice(bytes);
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
            match Start::of(&self.unread) {
                Start::Whole { frame, end } => {
                    self.unread.drain(..end);
                    return Some(frame);
                }
                Start::Broken => {
                    self.unread.drain(..1);
                }
                Start::Unfinished => return None,
            }
        }
    }
}

enum Start {
    Whole { frame: Frame, end: usize },
    Broken,
    Unfinished,
}

impl Start {
    fn of(from_start: &[u8]) -> Start {
        let Some(header) = from_start.first_chunk::<HEADER_BYTES>() else {
            return Start::Unfinished;
        };
        let [
            start,
            control_low,
            control_high,
            command_low,
            command_high,
            length_low,
            length_high,
            fsn,
        ] = *header;
        let control = u16::from_le_bytes([control_low, control_high]);
        let payload_bytes = usize::from(u16::from_le_bytes([length_low, length_high]));
        if start != START || payload_bytes > PAYLOAD_BYTES_AT_MOST {
            return Start::Broken;
        }
        let payload_end = HEADER_BYTES + payload_bytes;
        let has_crc = control & CRC_FOLLOWS_BIT != 0;
        let end = payload_end + if has_crc { CRC_BYTES } else { 0 };
        let Some(whole) = from_start.get(..end) else {
            return Start::Unfinished;
        };
        let (checked, crc) = whole.split_at(payload_end);
        let crc_matches = crc
            .first_chunk::<CRC_BYTES>()
            .is_none_or(|crc| u16::from_le_bytes(*crc) == crc16(checked));
        if !crc_matches {
            return Start::Broken;
        }
        let frame = Frame {
            control,
            command: u16::from_le_bytes([command_low, command_high]),
            fsn,
            payload: checked[HEADER_BYTES..].to_vec(),
        };
        Start::Whole { frame, end }
    }
}

#[cfg(test)]
mod tests;
