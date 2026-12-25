use mars_ext_accessory::Deframer;

const PREFIX_BYTES: usize = 5;
const FROM_DEVICE: [u8; PREFIX_BYTES] = [0x09, 0xff, 0x00, 0x00, 0x01];
const TO_DEVICE: [u8; PREFIX_BYTES] = [0x08, 0xee, 0x00, 0x00, 0x00];
const COMMAND_AT: usize = 5;
const LENGTH_AT: usize = 7;
const BODY_AT: usize = 9;
const CHECKSUM_BYTES: usize = 1;
const FRAME_BYTES_AT_LEAST: usize = BODY_AT + CHECKSUM_BYTES;
const FRAME_BYTES_AT_MOST: usize = 1024;

pub(super) type Command = [u8; 2];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub command: Command,
    pub body: Vec<u8>,
}

#[must_use]
pub(super) fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

#[must_use]
pub(super) fn to_device(command: Command, body: &[u8]) -> Vec<u8> {
    encoded(TO_DEVICE, command, body)
}

#[cfg(test)]
#[must_use]
pub(super) fn from_device(command: Command, body: &[u8]) -> Vec<u8> {
    encoded(FROM_DEVICE, command, body)
}

fn encoded(prefix: [u8; PREFIX_BYTES], command: Command, body: &[u8]) -> Vec<u8> {
    let length = u16::try_from(FRAME_BYTES_AT_LEAST + body.len())
        .ok()
        .filter(|length| usize::from(*length) <= FRAME_BYTES_AT_MOST)
        .expect("a frame's body fits the longest frame");
    let mut frame = Vec::with_capacity(usize::from(length));
    frame.extend_from_slice(&prefix);
    frame.extend_from_slice(&command);
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(body);
    frame.push(checksum(&frame));
    frame
}

#[must_use]
pub(super) fn sole_to_device(bytes: &[u8]) -> Option<Frame> {
    match Start::of(TO_DEVICE, bytes) {
        Start::Whole { frame, end } if end == bytes.len() => Some(frame),
        Start::Whole { .. } | Start::Broken | Start::Unfinished => None,
    }
}

enum Start {
    Whole { frame: Frame, end: usize },
    Broken,
    Unfinished,
}

impl Start {
    fn of(prefix: [u8; PREFIX_BYTES], bytes: &[u8]) -> Start {
        let known = bytes.len().min(PREFIX_BYTES);
        if bytes[..known] != prefix[..known] {
            return Start::Broken;
        }
        let (Some(&low), Some(&high)) = (bytes.get(LENGTH_AT), bytes.get(LENGTH_AT + 1)) else {
            return Start::Unfinished;
        };
        let length = usize::from(u16::from_le_bytes([low, high]));
        if !(FRAME_BYTES_AT_LEAST..=FRAME_BYTES_AT_MOST).contains(&length) {
            return Start::Broken;
        }
        let Some(whole) = bytes.get(..length) else {
            return Start::Unfinished;
        };
        let (summed, sum) = whole.split_at(length - CHECKSUM_BYTES);
        if [checksum(summed)] != *sum {
            return Start::Broken;
        }
        let frame = Frame {
            command: [whole[COMMAND_AT], whole[COMMAND_AT + 1]],
            body: summed[BODY_AT..].to_vec(),
        };
        Start::Whole { frame, end: length }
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

    fn whole_start_after_the_first(&self) -> Option<usize> {
        let mut later = 1..self.unread.len();
        later.find(|&at| {
            let start = Start::of(FROM_DEVICE, &self.unread[at..]);
            matches!(start, Start::Whole { .. })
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
            match Start::of(FROM_DEVICE, &self.unread) {
                Start::Whole { frame, end } => {
                    self.unread.drain(..end);
                    return Some(frame);
                }
                Start::Broken => {
                    self.unread.drain(..1);
                }
                Start::Unfinished => {
                    let later = self.whole_start_after_the_first()?;
                    self.unread.drain(..later);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
