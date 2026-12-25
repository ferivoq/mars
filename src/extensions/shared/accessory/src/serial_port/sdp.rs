use thiserror::Error;

use super::records;

const ERROR: u8 = 0x01;
const SEARCH_ATTRIBUTES: u8 = 0x06;
const ATTRIBUTES_FOUND: u8 = 0x07;
const HEADER_BYTES: usize = 5;
const SERIAL_PORT_RECORDS: [u8; 5] = [0x35, 0x03, 0x19, 0x11, 0x01];
const AS_MANY_BYTES_AS_FIT: [u8; 2] = [0xff, 0xff];
const CLASSES_AND_PROTOCOLS: [u8; 8] = [0x35, 0x06, 0x09, 0x00, 0x01, 0x09, 0x00, 0x04];
const ASKED_BYTES: u16 = 15;
const CONTINUATION_BYTES_AT_MOST: usize = 16;
const LISTS_BYTES_AT_MOST: usize = 4096;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub(super) enum Unusable {
    #[error("is cut short or malformed")]
    Malformed,
    #[error("answers another question")]
    NotTheAnswer,
    #[error("is the error {0:#06x}")]
    Refused(u16),
    #[error("goes on without bringing anything")]
    Stalled,
    #[error("is longer than {} bytes", LISTS_BYTES_AT_MOST)]
    TooLong,
    #[error("lists no serial port")]
    NoSerialPort,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    AskAgain,
    Channel(u8),
}

#[derive(Clone, Copy, Default)]
struct Continuation {
    length: u8,
    state: [u8; CONTINUATION_BYTES_AT_MOST],
}

struct Part<'answer> {
    lists: &'answer [u8],
    continuation: Continuation,
}

#[derive(Default)]
pub(super) struct Lookup {
    transaction: u16,
    continuation: Continuation,
    lists: Vec<u8>,
}

impl Continuation {
    fn after(length: u8, following: &[u8]) -> Option<Continuation> {
        let given = following.get(..usize::from(length))?;
        let mut state = [0; CONTINUATION_BYTES_AT_MOST];
        state.get_mut(..given.len())?.copy_from_slice(given);
        Some(Continuation { length, state })
    }

    fn given(&self) -> &[u8] {
        let given = self.state.get(..usize::from(self.length));
        given.unwrap_or_default()
    }
}

impl Lookup {
    #[must_use]
    pub(super) fn request(&self) -> Vec<u8> {
        let continuation = self.continuation.given();
        let asked_bytes = ASKED_BYTES + 1 + u16::from(self.continuation.length);
        let mut request = vec![SEARCH_ATTRIBUTES];
        request.extend(self.transaction.to_be_bytes());
        request.extend(asked_bytes.to_be_bytes());
        request.extend(SERIAL_PORT_RECORDS);
        request.extend(AS_MANY_BYTES_AS_FIT);
        request.extend(CLASSES_AND_PROTOCOLS);
        request.push(self.continuation.length);
        request.extend(continuation);
        request
    }

    pub(super) fn answered(&mut self, answer: &[u8]) -> Result<Step, Unusable> {
        let part = part(answer, self.transaction)?;
        if self.lists.len() + part.lists.len() > LISTS_BYTES_AT_MOST {
            return Err(Unusable::TooLong);
        }
        self.lists.extend_from_slice(part.lists);
        if part.continuation.length == 0 {
            let channel = records::serial_port_channel(&self.lists);
            return channel.map(Step::Channel).ok_or(Unusable::NoSerialPort);
        }
        if part.lists.is_empty() {
            return Err(Unusable::Stalled);
        }
        self.continuation = part.continuation;
        self.transaction = self.transaction.wrapping_add(1);
        Ok(Step::AskAgain)
    }
}

fn part(answer: &[u8], transaction: u16) -> Result<Part<'_>, Unusable> {
    let header = answer.split_first_chunk::<HEADER_BYTES>();
    let (header, rest) = header.ok_or(Unusable::Malformed)?;
    let [kind, id_high, id_low, length_high, length_low] = *header;
    let length = u16::from_be_bytes([length_high, length_low]);
    let parameters = rest.get(..usize::from(length));
    let parameters = parameters.ok_or(Unusable::Malformed)?;
    if u16::from_be_bytes([id_high, id_low]) != transaction {
        return Err(Unusable::NotTheAnswer);
    }
    match kind {
        ATTRIBUTES_FOUND => attributes_found(parameters).ok_or(Unusable::Malformed),
        ERROR => Err(refusal(parameters)),
        _ => Err(Unusable::NotTheAnswer),
    }
}

fn attributes_found(parameters: &[u8]) -> Option<Part<'_>> {
    let (count, rest) = parameters.split_first_chunk::<2>()?;
    let count = usize::from(u16::from_be_bytes(*count));
    let (lists, rest) = rest.split_at_checked(count)?;
    let (&length, following) = rest.split_first()?;
    let continuation = Continuation::after(length, following)?;
    Some(Part {
        lists,
        continuation,
    })
}

fn refusal(parameters: &[u8]) -> Unusable {
    match parameters.first_chunk::<2>() {
        Some(code) => Unusable::Refused(u16::from_be_bytes(*code)),
        None => Unusable::Malformed,
    }
}

#[cfg(test)]
mod tests;
