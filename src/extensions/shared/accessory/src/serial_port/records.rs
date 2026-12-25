use std::iter;

const NIL: u8 = 0;
const UNSIGNED: u8 = 1;
const UUID: u8 = 3;
const SEQUENCE: u8 = 6;
const ALTERNATIVE: u8 = 7;
const KIND_SHIFT: u32 = 3;
const SIZE_MASK: u8 = 0b111;
const NUMBER_BYTES: usize = 4;
const SHORT_UUID_BYTES: usize = 2;
const FULL_UUID_BYTES: usize = 16;
const BASE_UUID_END: [u8; FULL_UUID_BYTES - NUMBER_BYTES] = [
    0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
];
const SERVICE_CLASSES: u32 = 0x0001;
const PROTOCOLS: u32 = 0x0004;
const SERIAL_PORT: u32 = 0x1101;
const RFCOMM: u32 = 0x0003;
const FIRST_CHANNEL: u8 = 1;
const LAST_CHANNEL: u8 = 30;
const NESTED_AT_MOST: u8 = 4;

#[derive(Clone, Copy)]
struct Element<'bytes> {
    kind: u8,
    body: &'bytes [u8],
}

struct Elements<'bytes>(&'bytes [u8]);

struct Record {
    is_serial_port: bool,
    channel: u8,
}

impl<'bytes> Iterator for Elements<'bytes> {
    type Item = Element<'bytes>;

    fn next(&mut self) -> Option<Element<'bytes>> {
        let (element, rest) = Element::first_of(self.0)?;
        self.0 = rest;
        Some(element)
    }
}

impl<'bytes> Element<'bytes> {
    fn first_of(bytes: &'bytes [u8]) -> Option<(Element<'bytes>, &'bytes [u8])> {
        let (&header, rest) = bytes.split_first()?;
        let kind = header >> KIND_SHIFT;
        let (length, rest) = match header & SIZE_MASK {
            0 => (usize::from(kind != NIL), rest),
            doublings @ 1..=4 => (1_usize << doublings, rest),
            5 => {
                let (&length, rest) = rest.split_first()?;
                (usize::from(length), rest)
            }
            6 => {
                let (length, rest) = rest.split_first_chunk::<2>()?;
                (usize::from(u16::from_be_bytes(*length)), rest)
            }
            _ => {
                let (length, rest) = rest.split_first_chunk::<4>()?;
                (usize::try_from(u32::from_be_bytes(*length)).ok()?, rest)
            }
        };
        let (body, rest) = rest.split_at_checked(length)?;
        Some((Element { kind, body }, rest))
    }

    fn parts(self) -> Option<Elements<'bytes>> {
        let holds_elements = matches!(self.kind, SEQUENCE | ALTERNATIVE);
        holds_elements.then_some(Elements(self.body))
    }

    fn unsigned(self) -> Option<u32> {
        if self.kind == UNSIGNED {
            big_endian(self.body)
        } else {
            None
        }
    }

    fn uuid(self) -> Option<u32> {
        if self.kind != UUID {
            return None;
        }
        match self.body.len() {
            SHORT_UUID_BYTES | NUMBER_BYTES => big_endian(self.body),
            FULL_UUID_BYTES => big_endian(self.body.strip_suffix(&BASE_UUID_END)?),
            _ => None,
        }
    }
}

fn big_endian(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut number = [0; NUMBER_BYTES];
    let leading_zeros = NUMBER_BYTES.checked_sub(bytes.len())?;
    number.get_mut(leading_zeros..)?.copy_from_slice(bytes);
    Some(u32::from_be_bytes(number))
}

#[must_use]
pub(super) fn serial_port_channel(attribute_lists: &[u8]) -> Option<u8> {
    let (lists, _) = Element::first_of(attribute_lists)?;
    let with_a_channel: Vec<Record> = lists.parts()?.filter_map(record).collect();
    let serial_port = with_a_channel.iter().find(|record| record.is_serial_port);
    let chosen = serial_port.or(with_a_channel.first())?;
    Some(chosen.channel)
}

fn record(attributes: Element<'_>) -> Option<Record> {
    let mut attributes = attributes.parts()?;
    let mut is_serial_port = false;
    let mut channel = None;
    while let (Some(id), Some(value)) = (attributes.next(), attributes.next()) {
        match id.unsigned() {
            Some(SERVICE_CLASSES) => is_serial_port = lists_the_serial_port(value),
            Some(PROTOCOLS) => channel = rfcomm_channel(value, NESTED_AT_MOST),
            _ => {}
        }
    }
    Some(Record {
        is_serial_port,
        channel: channel?,
    })
}

fn lists_the_serial_port(classes: Element<'_>) -> bool {
    let Some(mut classes) = classes.parts() else {
        return false;
    };
    classes.any(|class| class.uuid() == Some(SERIAL_PORT))
}

fn rfcomm_channel(protocols: Element<'_>, nested_at_most: u8) -> Option<u8> {
    let mut parts = protocols.parts()?;
    let first = parts.next()?;
    if first.uuid() == Some(RFCOMM) {
        let channel = u8::try_from(parts.next()?.unsigned()?).ok()?;
        let allowed = FIRST_CHANNEL..=LAST_CHANNEL;
        return allowed.contains(&channel).then_some(channel);
    }
    let deeper = nested_at_most.checked_sub(1)?;
    let mut nested = iter::once(first).chain(parts);
    nested.find_map(|part| rfcomm_channel(part, deeper))
}

#[cfg(test)]
mod tests;
