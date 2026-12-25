use mars_ext_accessory::Deframer;

pub(super) const HEADER_BYTES: usize = 4;
const BLOCKS: u8 = 32;
const OPERATOR_BITS: u8 = 0x0f;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Address {
    pub block: u8,
    pub function: u8,
}

impl Address {
    pub(super) const VERSION: Address = Address::at(0, 1);
    pub(super) const PRODUCT: Address = Address::at(0, 3);
    pub(super) const FIRMWARE: Address = Address::at(0, 5);
    pub(super) const PROMPTS: Address = Address::at(1, 3);
    pub(super) const AUTO_OFF: Address = Address::at(1, 4);
    pub(super) const CNC: Address = Address::at(1, 5);
    pub(super) const ANR: Address = Address::at(1, 6);
    pub(super) const EQ: Address = Address::at(1, 7);
    pub(super) const SHORTCUT: Address = Address::at(1, 9);
    pub(super) const MULTIPOINT: Address = Address::at(1, 10);
    pub(super) const SELF_VOICE: Address = Address::at(1, 11);
    pub(super) const BATTERY: Address = Address::at(2, 2);
    pub(super) const NOTIFICATIONS: Address = Address::at(9, 2);
    pub(super) const ALL_MODES: Address = Address::at(31, 1);
    pub(super) const CURRENT_MODE: Address = Address::at(31, 3);
    pub(super) const MODE_CONFIG: Address = Address::at(31, 6);

    #[must_use]
    pub(super) const fn at(block: u8, function: u8) -> Address {
        Address { block, function }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    Set,
    Get,
    SetGet,
    Status,
    Error,
    Start,
    Result,
    Processing,
}

impl Operator {
    const BY_BITS: [Operator; 8] = [
        Operator::Set,
        Operator::Get,
        Operator::SetGet,
        Operator::Status,
        Operator::Error,
        Operator::Start,
        Operator::Result,
        Operator::Processing,
    ];

    #[must_use]
    pub(super) fn of(flags: u8) -> Option<Operator> {
        let bits = usize::from(flags & OPERATOR_BITS);
        Operator::BY_BITS.get(bits).copied()
    }

    #[must_use]
    pub(super) fn bits(self) -> u8 {
        match self {
            Operator::Set => 0,
            Operator::Get => 1,
            Operator::SetGet => 2,
            Operator::Status => 3,
            Operator::Error => 4,
            Operator::Start => 5,
            Operator::Result => 6,
            Operator::Processing => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub address: Address,
    pub operator: Operator,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Message {
    Frame(Frame),
    NotBmap,
}

#[derive(Default)]
pub(super) struct Frames {
    unread: Vec<u8>,
}

impl Frames {
    fn not_bmap(&mut self) -> Message {
        self.unread.clear();
        Message::NotBmap
    }
}

impl Deframer for Frames {
    fn received(&mut self, bytes: &[u8]) {
        self.unread.extend_from_slice(bytes);
    }
}

impl Iterator for Frames {
    type Item = Message;

    fn next(&mut self) -> Option<Message> {
        let block = *self.unread.first()?;
        if block >= BLOCKS {
            return Some(self.not_bmap());
        }
        let [_, function, flags, length] = self.unread.first_chunk::<HEADER_BYTES>().copied()?;
        let Some(operator) = Operator::of(flags) else {
            return Some(self.not_bmap());
        };
        let whole = HEADER_BYTES + usize::from(length);
        if self.unread.len() < whole {
            return None;
        }
        let payload = self.unread[HEADER_BYTES..whole].to_vec();
        self.unread.drain(..whole);
        Some(Message::Frame(Frame {
            address: Address::at(block, function),
            operator,
            payload,
        }))
    }
}

#[must_use]
pub(super) fn encoded(address: Address, operator: Operator, payload: &[u8]) -> Option<Vec<u8>> {
    let length = u8::try_from(payload.len()).ok()?;
    let mut frame = vec![address.block, address.function, operator.bits(), length];
    frame.extend_from_slice(payload);
    Some(frame)
}

#[cfg(test)]
mod tests;
