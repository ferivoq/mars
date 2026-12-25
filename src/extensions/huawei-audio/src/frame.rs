use mars_ext_accessory::Deframer;
use thiserror::Error;

const START: u8 = 0x5a;
const WHOLE_FRAME: u8 = 0x00;
const START_AND_LENGTH_BYTES: usize = 3;
const SLICE_AND_ID_BYTES: usize = 3;
const CRC_BYTES: usize = 2;
const BODY_BYTES_AT_MOST: usize = 1024;
const LENGTH_BYTES_AT_MOST: usize = 2;
const LENGTH_MORE_BIT: u8 = 0x80;
const LENGTH_BITS: u8 = 0x7f;
const LENGTH_GROUP_BITS: u32 = 7;
const CRC_POLYNOMIAL: u16 = 0x1021;
const CRC_TOP_BIT: u16 = 0x8000;

pub(super) const VALUE_BYTES_AT_MOST: usize = 127;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Id {
    pub service: u8,
    pub command: u8,
}

impl Id {
    #[must_use]
    pub(super) const fn new(service: u8, command: u8) -> Id {
        Id { service, command }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tlv {
    pub tag: u8,
    pub value: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub id: Id,
    pub tlvs: Vec<Tlv>,
}

impl Frame {
    #[must_use]
    pub(super) fn value(&self, tag: u8) -> Option<&[u8]> {
        let tlv = self.tlvs.iter().find(|tlv| tlv.tag == tag)?;
        Some(&tlv.value)
    }

    #[must_use]
    pub(super) fn byte(&self, tag: u8) -> Option<u8> {
        match self.value(tag)? {
            [byte] => Some(*byte),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn value_sizes(&self) -> Vec<(u8, usize)> {
        let tlvs = self.tlvs.iter();
        tlvs.map(|tlv| (tlv.tag, tlv.value.len())).collect()
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{0} bytes is more than a frame to the earbuds holds")]
pub(super) struct TooLong(pub usize);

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

pub(super) fn encoded(id: Id, tlvs: &[(u8, &[u8])]) -> Result<Vec<u8>, TooLong> {
    let mut body = vec![WHOLE_FRAME, id.service, id.command];
    for (tag, value) in tlvs {
        let length = u8::try_from(value.len())
            .ok()
            .filter(|length| usize::from(*length) <= VALUE_BYTES_AT_MOST)
            .ok_or(TooLong(value.len()))?;
        body.push(*tag);
        body.push(length);
        body.extend_from_slice(value);
    }
    let length = u16::try_from(body.len())
        .ok()
        .filter(|length| usize::from(*length) <= BODY_BYTES_AT_MOST)
        .ok_or(TooLong(body.len()))?;
    let mut frame = Vec::with_capacity(START_AND_LENGTH_BYTES + body.len() + CRC_BYTES);
    frame.push(START);
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&body);
    let crc = crc16(&frame);
    frame.extend_from_slice(&crc.to_be_bytes());
    Ok(frame)
}

#[must_use]
pub(super) fn the_only_frame_in(bytes: &[u8]) -> Option<Frame> {
    match Start::of(bytes) {
        Start::Whole { frame, end } if end == bytes.len() => frame,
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

    fn whole_after_the_first_start(&self) -> Option<(Option<Frame>, usize)> {
        let mut later_starts = (1..self.unread.len()).filter(|&at| self.unread[at] == START);
        later_starts.find_map(|at| match Start::of(&self.unread[at..]) {
            Start::Whole { frame, end } => Some((frame, at + end)),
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
            let (frame, end) = match Start::of(&self.unread) {
                Start::Whole { frame, end } => (frame, end),
                Start::Broken => {
                    self.unread.drain(..1);
                    continue;
                }
                Start::Unfinished => self.whole_after_the_first_start()?,
            };
            self.unread.drain(..end);
            if let Some(frame) = frame {
                return Some(frame);
            }
        }
    }
}

enum Start {
    Whole { frame: Option<Frame>, end: usize },
    Broken,
    Unfinished,
}

impl Start {
    fn of(from_start: &[u8]) -> Start {
        if from_start.first().is_some_and(|&first| first != START) {
            return Start::Broken;
        }
        let (Some(&high), Some(&low)) = (from_start.get(1), from_start.get(2)) else {
            return Start::Unfinished;
        };
        let body_bytes = usize::from(u16::from_be_bytes([high, low]));
        if !(SLICE_AND_ID_BYTES..=BODY_BYTES_AT_MOST).contains(&body_bytes) {
            return Start::Broken;
        }
        let crc_at = START_AND_LENGTH_BYTES + body_bytes;
        let end = crc_at + CRC_BYTES;
        let Some(crc) = from_start.get(crc_at..end) else {
            return Start::Unfinished;
        };
        if crc != crc16(&from_start[..crc_at]).to_be_bytes().as_slice() {
            return Start::Broken;
        }
        Start::Whole {
            frame: read(&from_start[START_AND_LENGTH_BYTES..crc_at]),
            end,
        }
    }
}

fn read(body: &[u8]) -> Option<Frame> {
    let [slice, service, command, tlvs @ ..] = body else {
        return None;
    };
    if *slice != WHOLE_FRAME {
        return None;
    }
    Some(Frame {
        id: Id::new(*service, *command),
        tlvs: tlvs_in(tlvs)?,
    })
}

fn tlvs_in(mut bytes: &[u8]) -> Option<Vec<Tlv>> {
    let mut tlvs = Vec::new();
    while let Some((&tag, after_tag)) = bytes.split_first() {
        let (length, after_length) = length_in(after_tag)?;
        let value = after_length.get(..length)?;
        tlvs.push(Tlv {
            tag,
            value: value.to_vec(),
        });
        bytes = &after_length[length..];
    }
    Some(tlvs)
}

fn length_in(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut length = 0_usize;
    for (at, &byte) in bytes.iter().enumerate().take(LENGTH_BYTES_AT_MOST) {
        length = (length << LENGTH_GROUP_BITS) | usize::from(byte & LENGTH_BITS);
        if byte & LENGTH_MORE_BIT == 0 {
            return Some((length, &bytes[at + 1..]));
        }
    }
    None
}

#[cfg(test)]
mod tests;
