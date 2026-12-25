use thiserror::Error;

use super::command;
use super::frame;
use super::frame::Command;
use super::modes::ModeLayout;

const EQUALIZER_BODY_BYTES: usize = 10;

#[cfg(test)]
pub(super) const NAMED: &[Command] = &[
    [0x01, 0x05],
    [0x01, 0x0f],
    [0x01, 0x7f],
    [0x01, 0x86],
    [0x01, 0x87],
    [0x01, 0x89],
    [0x01, 0xff],
    [0x02, 0x83],
    [0x02, 0x86],
    [0x02, 0x8b],
    [0x03, 0x86],
    [0x03, 0x87],
    [0x04, 0x81],
    [0x04, 0x82],
    [0x04, 0x83],
    [0x04, 0x84],
    [0x04, 0x86],
    [0x05, 0x01],
    [0x05, 0x81],
    [0x06, 0x82],
    [0x09, 0x01],
    [0x0b, 0x01],
    [0x0b, 0x81],
    [0x0b, 0x82],
    [0x0b, 0x83],
    [0x0b, 0x84],
    [0x0b, 0x85],
    [0x0f, 0x01],
    [0x10, 0x82],
    [0x10, 0x85],
    [0x10, 0x86],
    [0x10, 0x89],
    [0x20, 0x81],
    [0x20, 0x82],
];

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error(
    "{first:#04x} {second:#04x} with a body of {body_bytes} bytes is never sent to the accessory"
)]
pub(super) struct NeverSent {
    first: u8,
    second: u8,
    body_bytes: usize,
}

pub(super) fn sendable(id: Command, body: &[u8]) -> Result<(), NeverSent> {
    let allowed = match id {
        command::STATE => body.is_empty(),
        command::SET_SOUND_MODES => ModeLayout::ALL
            .iter()
            .any(|layout| layout.body_bytes() == body.len()),
        command::SET_EQUALIZER => body.len() == EQUALIZER_BODY_BYTES,
        command::SET_WEAR_DETECTION | command::SET_TOUCH_TONE | command::SET_WEARING_TONE => {
            matches!(body, [0 | 1])
        }
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(NeverSent {
            first: id[0],
            second: id[1],
            body_bytes: body.len(),
        })
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    match frame::sole_to_device(bytes) {
        Some(frame) => sendable(frame.command, &frame.body).is_err(),
        None => true,
    }
}

#[cfg(test)]
mod tests;
