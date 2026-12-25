use mars_ext_accessory::Deframer;

const START: u8 = 0x3e;
const END: u8 = 0x3c;
const ESCAPE: u8 = 0x3d;
const ESCAPED_BIT: u8 = 0x10;
const KIND_ACK: u8 = 0x01;
const KIND_TABLE_ONE: u8 = 0x0c;
const KIND_TABLE_TWO: u8 = 0x0e;
const HEADER_BYTES: usize = 6;
const MARKER_BYTES: usize = 2;
const CHECKSUM_BYTES: usize = 1;
const UNREAD_BYTES_AT_MOST: usize = 4096;
pub(super) const SEQUENCES: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Table {
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Ack,
    Data(Table),
}

impl Kind {
    fn wire(self) -> u8 {
        match self {
            Kind::Ack => KIND_ACK,
            Kind::Data(Table::One) => KIND_TABLE_ONE,
            Kind::Data(Table::Two) => KIND_TABLE_TWO,
        }
    }

    fn from_wire(wire: u8) -> Option<Kind> {
        match wire {
            KIND_ACK => Some(Kind::Ack),
            KIND_TABLE_ONE => Some(Kind::Data(Table::One)),
            KIND_TABLE_TWO => Some(Kind::Data(Table::Two)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub kind: Kind,
    pub seq: u8,
    pub payload: Vec<u8>,
}

#[must_use]
pub(super) fn checksum(bytes: &[u8]) -> u8 {
    bytes
        .iter()
        .fold(0, |sum: u8, byte| sum.wrapping_add(*byte))
}

#[must_use]
pub(super) fn encoded(kind: Kind, seq: u8, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len())
        .expect("a payload's length fits the four length bytes of the header");
    let mut body = Vec::with_capacity(HEADER_BYTES + payload.len() + CHECKSUM_BYTES);
    body.push(kind.wire());
    body.push(seq);
    body.extend_from_slice(&length.to_be_bytes());
    body.extend_from_slice(payload);
    body.push(checksum(&body));
    let mut frame = Vec::with_capacity(body.len() + MARKER_BYTES);
    frame.push(START);
    for byte in body {
        if matches!(byte, START | END | ESCAPE) {
            frame.push(ESCAPE);
            frame.push(byte & !ESCAPED_BIT);
        } else {
            frame.push(byte);
        }
    }
    frame.push(END);
    frame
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
            let Some(end) = self.unread.iter().position(|&byte| byte == END) else {
                if self.unread.len() > UNREAD_BYTES_AT_MOST {
                    self.unread.clear();
                }
                return None;
            };
            let marked: Vec<u8> = self.unread.drain(..=end).collect();
            let last_start = marked.iter().rposition(|&byte| byte == START).unwrap_or(0);
            if let Some(frame) = parsed(&marked[last_start + 1..end]) {
                return Some(frame);
            }
        }
    }
}

fn parsed(escaped: &[u8]) -> Option<Frame> {
    let body = unescaped(escaped)?;
    let (sum, summed) = body.split_last()?;
    if summed.len() < HEADER_BYTES || checksum(summed) != *sum {
        return None;
    }
    let kind = Kind::from_wire(summed[0])?;
    let seq = summed[1];
    if seq >= SEQUENCES {
        return None;
    }
    let length = u32::from_be_bytes([summed[2], summed[3], summed[4], summed[5]]);
    let payload = &summed[HEADER_BYTES..];
    if usize::try_from(length).ok() != Some(payload.len()) {
        return None;
    }
    Some(Frame {
        kind,
        seq,
        payload: payload.to_vec(),
    })
}

fn unescaped(escaped: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(escaped.len());
    let mut rest = escaped.iter().copied();
    while let Some(byte) = rest.next() {
        if byte == ESCAPE {
            bytes.push(rest.next()? | ESCAPED_BIT);
        } else {
            bytes.push(byte);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests;
