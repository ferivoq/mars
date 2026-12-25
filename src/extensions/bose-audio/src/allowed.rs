use thiserror::Error;

use super::frame::Address;
use super::frame::HEADER_BYTES;
use super::frame::Operator;

pub(super) const NOTIFICATIONS_ON: [u8; 5] = [0x01, 0x00, 0x05, 0x02, 0x37];
const MODE_SWITCH_BYTES: usize = 2;

const READ: [Address; 13] = [
    Address::VERSION,
    Address::PRODUCT,
    Address::FIRMWARE,
    Address::PROMPTS,
    Address::AUTO_OFF,
    Address::CNC,
    Address::ANR,
    Address::EQ,
    Address::SHORTCUT,
    Address::MULTIPOINT,
    Address::SELF_VOICE,
    Address::BATTERY,
    Address::CURRENT_MODE,
];

const WRITTEN: [(Address, usize); 8] = [
    (Address::PROMPTS, 1),
    (Address::AUTO_OFF, 1),
    (Address::CNC, 2),
    (Address::ANR, 1),
    (Address::EQ, 2),
    (Address::SHORTCUT, 3),
    (Address::MULTIPOINT, 1),
    (Address::SELF_VOICE, 2),
];

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error(
    "[{block}.{function}] {operator:?} with {payload_bytes} bytes is never sent to the accessory"
)]
pub(super) struct NeverSent {
    pub block: u8,
    pub function: u8,
    pub operator: Operator,
    pub payload_bytes: usize,
}

#[must_use]
pub(super) fn allowed(address: Address, operator: Operator, payload: &[u8]) -> bool {
    match operator {
        Operator::Get => payload.is_empty() && READ.contains(&address),
        Operator::SetGet => {
            let enables_notifications =
                address == Address::NOTIFICATIONS && payload == NOTIFICATIONS_ON;
            enables_notifications || WRITTEN.contains(&(address, payload.len()))
        }
        Operator::Start => {
            let lists_modes = address == Address::ALL_MODES && payload.is_empty();
            let switches_mode =
                address == Address::CURRENT_MODE && payload.len() == MODE_SWITCH_BYTES;
            lists_modes || switches_mode
        }
        Operator::Set
        | Operator::Status
        | Operator::Error
        | Operator::Result
        | Operator::Processing => false,
    }
}

pub(super) fn sendable(
    address: Address,
    operator: Operator,
    payload: &[u8],
) -> Result<(), NeverSent> {
    if allowed(address, operator, payload) {
        Ok(())
    } else {
        Err(NeverSent {
            block: address.block,
            function: address.function,
            operator,
            payload_bytes: payload.len(),
        })
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    let Some([block, function, flags, length]) = bytes.first_chunk::<HEADER_BYTES>().copied()
    else {
        return true;
    };
    let payload = &bytes[HEADER_BYTES..];
    let whole = payload.len() == usize::from(length);
    match Operator::of(flags) {
        Some(operator) if whole && flags == operator.bits() => {
            !allowed(Address::at(block, function), operator, payload)
        }
        Some(_) | None => true,
    }
}

#[cfg(test)]
mod tests;
