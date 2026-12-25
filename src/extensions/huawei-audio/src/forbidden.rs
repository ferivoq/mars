use thiserror::Error;

use super::frame;
use super::frame::Id;
use super::frame::VALUE_BYTES_AT_MOST;
use super::ids;

const DEVICE_SERVICE: u8 = 0x01;
const EARPHONES_SERVICE: u8 = 0x2b;
const VOICE_LANGUAGE_SERVICE: u8 = 0x0c;
const UPDATE_AND_FILE_SERVICES: [u8; 5] = [0x09, 0x0a, 0x1c, 0x28, 0x2c];
const DEVICE_COMMANDS_NEVER_SENT: [u8; 7] = [0x01, 0x0d, 0x0e, 0x0f, 0x13, 0x28, 0x39];
const EARPHONES_COMMANDS_NEVER_SENT: [u8; 8] = [0x2e, 0x2f, 0x31, 0x32, 0x33, 0x5d, 0x92, 0xb4];
const VOICE_LANGUAGE_WRITE: u8 = 0x01;
const NO_VALUE: usize = 0;
const ONE_BYTE: usize = 1;
const MODE_AND_LEVEL: usize = 2;
const ONE_TAG: &[&[u8]] = &[&[1]];
const LEFT_AND_RIGHT: &[u8] = &[1, 2];
const ONE_SIDE: &[&[u8]] = &[&[1], &[2]];
const BOTH_SIDES: &[&[u8]] = &[&[1, 2]];
const ABOUT_TAGS: &[u8] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
];
const SENT: &[Sent] = &[
    read(ids::BATTERY_READ, &[&[1, 2, 3]]),
    read(ids::ABOUT_READ, &[ABOUT_TAGS]),
    read(ids::NOISE_READ, &[LEFT_AND_RIGHT]),
    write(ids::NOISE_WRITE, MODE_AND_LEVEL, ONE_TAG),
    read(ids::AUTO_PAUSE_READ, ONE_TAG),
    write(ids::AUTO_PAUSE_WRITE, ONE_BYTE, ONE_TAG),
    read(ids::LOW_LATENCY, &[&[2]]),
    write(ids::LOW_LATENCY, ONE_BYTE, ONE_TAG),
    read(ids::SOUND_QUALITY_READ, ONE_TAG),
    write(ids::SOUND_QUALITY_WRITE, ONE_BYTE, ONE_TAG),
    read(ids::EQUALIZER_READ, &[&[1, 2, 3, 4, 5, 6, 7, 8]]),
    write(ids::EQUALIZER_WRITE, ONE_BYTE, ONE_TAG),
    read(ids::DOUBLE_TAP_READ, &[LEFT_AND_RIGHT]),
    write(ids::DOUBLE_TAP_WRITE, ONE_BYTE, ONE_SIDE),
    read(ids::TRIPLE_TAP_READ, &[LEFT_AND_RIGHT]),
    write(ids::TRIPLE_TAP_WRITE, ONE_BYTE, ONE_SIDE),
    read(ids::LONG_TAP_READ, &[LEFT_AND_RIGHT]),
    write(ids::LONG_TAP_WRITE, ONE_BYTE, ONE_SIDE),
    read(ids::NOISE_CYCLE_READ, &[LEFT_AND_RIGHT]),
    write(ids::NOISE_CYCLE_WRITE, ONE_BYTE, ONE_SIDE),
    read(ids::SWIPE_READ, &[LEFT_AND_RIGHT]),
    write(ids::SWIPE_WRITE, ONE_BYTE, BOTH_SIDES),
];

struct Sent {
    id: Id,
    bytes_in_each_value: usize,
    tag_lists: &'static [&'static [u8]],
}

const fn read(id: Id, tag_lists: &'static [&'static [u8]]) -> Sent {
    Sent {
        id,
        bytes_in_each_value: NO_VALUE,
        tag_lists,
    }
}

const fn write(id: Id, bytes_in_each_value: usize, tag_lists: &'static [&'static [u8]]) -> Sent {
    Sent {
        id,
        bytes_in_each_value,
        tag_lists,
    }
}

impl Sent {
    fn takes(&self, id: Id, values: &[(u8, usize)]) -> bool {
        let tags: Vec<u8> = values.iter().map(|(tag, _)| *tag).collect();
        let mut sizes = values.iter().map(|(_, bytes)| *bytes);
        self.id == id
            && self.tag_lists.contains(&tags.as_slice())
            && sizes.all(|bytes| bytes == self.bytes_in_each_value)
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub(super) enum NeverSent {
    #[error("{0:#04x} {1:#04x} is never sent to the earbuds")]
    OnTheList(u8, u8),
    #[error("{0:#04x} {1:#04x} is not sent to the earbuds with these tags and value sizes")]
    NotBuilt(u8, u8),
    #[error("not one whole frame")]
    NotOneFrame,
}

#[must_use]
pub(super) fn on_the_list(id: Id) -> bool {
    match id.service {
        DEVICE_SERVICE => DEVICE_COMMANDS_NEVER_SENT.contains(&id.command),
        EARPHONES_SERVICE => EARPHONES_COMMANDS_NEVER_SENT.contains(&id.command),
        VOICE_LANGUAGE_SERVICE => id.command == VOICE_LANGUAGE_WRITE,
        service => UPDATE_AND_FILE_SERVICES.contains(&service),
    }
}

pub(super) fn sendable(id: Id, values: &[(u8, usize)]) -> Result<(), NeverSent> {
    if on_the_list(id) {
        return Err(NeverSent::OnTheList(id.service, id.command));
    }
    if SENT.iter().any(|sent| sent.takes(id, values)) {
        Ok(())
    } else {
        Err(NeverSent::NotBuilt(id.service, id.command))
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    let Some(frame) = frame::the_only_frame_in(bytes) else {
        return true;
    };
    let values = frame.value_sizes();
    let too_long = values.iter().any(|(_, bytes)| *bytes > VALUE_BYTES_AT_MOST);
    too_long || sendable(frame.id, &values).is_err()
}

#[cfg(test)]
mod tests;
