use thiserror::Error;

use super::frame;
use super::frame::Frames;
use super::frame::Kind;
use super::frame::Table;
use super::request::Generation;

const FIRMWARE_UPDATE_IDS: [u8; 2] = [0x30, 0x3f];
const LE_AUDIO_IDS_TABLE_ONE: [u8; 2] = [0x40, 0x4d];
const LE_AUDIO_IDS_TABLE_TWO: [u8; 2] = [0x60, 0x69];
const TEST_V2: u8 = 0x0f;
const BLUETOOTH_DEVICE_INFO: u8 = 0x1c;
const POWER_OFF_V1_OR_BATTERY_V2: u8 = 0x22;
const POWER_SET_STATUS: u8 = 0x24;
const LINK_CONTROL_V1: u8 = 0x2e;
const NOISE_SET_STATUS: u8 = 0x64;
const NOISE_GET_PARAM: u8 = 0x66;
const NOISE_SET_PARAM: u8 = 0x68;
const NOISE_TEST_MODE: u8 = 0x40;
const ALERT_SET_PARAM: u8 = 0x98;
const LOG_SET_STATUS: u8 = 0xc4;
const SYSTEM_SET_PARAM: u8 = 0xf8;
const TEST_V1: u8 = 0xff;
const SYSTEM_VOICE_ASSISTANT_V2_OR_AUTO_OFF_V1: u8 = 0x04;
const SYSTEM_RESET_SETTINGS: u8 = 0x09;
const SYSTEM_TAP_TEST_MODE: u8 = 0x0b;
const AUTO_OFF_V1_ELEMENTS: u8 = 0x01;
const AUTO_OFF_V1_SET_BYTES: usize = 5;
const BATTERY_V2_GET_BYTES: usize = 2;
const PERIPHERAL_SET_STATUS: u8 = 0x34;
const PERIPHERAL_GET_PARAM: u8 = 0x36;
const PERIPHERAL_SET_PARAM: u8 = 0x38;
const PERIPHERAL_SET_EXTENDED_PARAM: u8 = 0x3c;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("a command of the bytes {0:02x?} is never sent to the headphones")]
pub(super) struct NeverSent(pub Vec<u8>);

struct Shape {
    table: Table,
    starts: &'static [u8],
    least: usize,
    most: usize,
}

const fn one(starts: &'static [u8], bytes: usize) -> Shape {
    Shape {
        table: Table::One,
        starts,
        least: bytes,
        most: bytes,
    }
}

const fn two(starts: &'static [u8], bytes: usize) -> Shape {
    Shape {
        table: Table::Two,
        starts,
        least: bytes,
        most: bytes,
    }
}

const EQ_SET_V2: Shape = Shape {
    table: Table::One,
    starts: &[0x58, 0x00],
    least: 4,
    most: 14,
};

const SENT_V1: &[Shape] = &[
    one(&[0x00, 0x00], 2),
    one(&[0x04, 0x01], 2),
    one(&[0x04, 0x02], 2),
    one(&[0x06, 0x00], 2),
    one(&[0x10, 0x00], 2),
    one(&[0x10, 0x01], 2),
    one(&[0x10, 0x02], 2),
    one(&[0x18, 0x00], 2),
    one(&[0x50, 0x01, 0x01], 3),
    one(&[0x56, 0x01], 2),
    one(&[0x58, 0x01], 4),
    one(&[0x66, 0x02], 2),
    one(&[0x68, 0x02], 8),
    one(&[0xd0, 0xd1, 0x01], 3),
    one(&[0xd0, 0xd2, 0x01], 3),
    one(&[0xd0, 0xd3, 0x01], 3),
    one(&[0xd6, 0xd1], 2),
    one(&[0xd6, 0xd2], 2),
    one(&[0xd6, 0xd3], 2),
    one(&[0xd8, 0xd1, 0x01], 4),
    one(&[0xd8, 0xd2, 0x01], 4),
    one(&[0xd8, 0xd3, 0x01], 4),
    one(&[0xe6, 0x02], 2),
    one(&[0xe8, 0x02, 0x00], 4),
    one(&[0xf0, 0x04], 2),
    one(&[0xf6, 0x04], 2),
    one(&[0xf8, 0x04, 0x01], 5),
    two(&[0x46, 0x01, 0x01], 3),
    two(&[0x48, 0x01, 0x01], 4),
];

const SENT_V2: &[Shape] = &[
    one(&[0x00, 0x00], 2),
    one(&[0x04, 0x01], 2),
    one(&[0x04, 0x02], 2),
    one(&[0x06, 0x00], 2),
    two(&[0x06, 0x00], 2),
    one(&[0x12, 0x02], 2),
    one(&[0x22, 0x00], 2),
    one(&[0x22, 0x01], 2),
    one(&[0x22, 0x02], 2),
    one(&[0x22, 0x08], 2),
    one(&[0x22, 0x09], 2),
    one(&[0x22, 0x0a], 2),
    one(&[0x26, 0x05], 2),
    one(&[0x28, 0x05], 4),
    one(&[0x50, 0x00, 0x01], 3),
    one(&[0x56, 0x00], 2),
    EQ_SET_V2,
    one(&[0x66, 0x17], 2),
    one(&[0x68, 0x17, 0x01], 7),
    one(&[0xd0, 0xd1, 0x01], 3),
    one(&[0xd0, 0xd2, 0x01], 3),
    one(&[0xd0, 0xd3, 0x01], 3),
    one(&[0xd0, 0xd4, 0x01], 3),
    one(&[0xd6, 0xd1], 2),
    one(&[0xd6, 0xd2], 2),
    one(&[0xd6, 0xd3], 2),
    one(&[0xd6, 0xd4], 2),
    one(&[0xd8, 0xd1, 0x00], 4),
    one(&[0xd8, 0xd2, 0x00], 4),
    one(&[0xd8, 0xd3, 0x00], 4),
    one(&[0xd8, 0xd4, 0x00], 4),
    one(&[0xe6, 0x01], 2),
    one(&[0xe8, 0x01], 3),
    one(&[0xf6, 0x01], 2),
    one(&[0xf6, 0x0c], 2),
    one(&[0xf8, 0x01], 3),
    one(&[0xf8, 0x0c], 4),
    one(&[0xfa, 0x0c], 2),
    one(&[0xfc, 0x0c], 4),
    two(&[0x46, 0x01], 2),
    two(&[0x46, 0x20], 2),
    two(&[0x48, 0x01], 3),
    two(&[0x48, 0x20], 4),
];

const GENERATIONS: [Generation; 2] = [Generation::V1, Generation::V2];

const fn sent_by(generation: Generation) -> &'static [Shape] {
    match generation {
        Generation::V1 => SENT_V1,
        Generation::V2 => SENT_V2,
    }
}

fn within(id: u8, ends: [u8; 2]) -> bool {
    (ends[0]..=ends[1]).contains(&id)
}

#[must_use]
pub(super) fn on_the_list(generation: Generation, table: Table, payload: &[u8]) -> bool {
    let Some(&id) = payload.first() else {
        return true;
    };
    let inquired = payload.get(1).copied();
    match table {
        Table::One => match id {
            TEST_V2
            | BLUETOOTH_DEVICE_INFO
            | POWER_SET_STATUS
            | LINK_CONTROL_V1
            | NOISE_SET_STATUS
            | ALERT_SET_PARAM
            | LOG_SET_STATUS
            | TEST_V1 => true,
            POWER_OFF_V1_OR_BATTERY_V2 => {
                generation == Generation::V1 || payload.len() != BATTERY_V2_GET_BYTES
            }
            NOISE_GET_PARAM | NOISE_SET_PARAM => inquired == Some(NOISE_TEST_MODE),
            SYSTEM_SET_PARAM => system_set_on_the_list(generation, payload),
            _ => within(id, FIRMWARE_UPDATE_IDS) || within(id, LE_AUDIO_IDS_TABLE_ONE),
        },
        Table::Two => {
            matches!(
                id,
                PERIPHERAL_SET_STATUS
                    | PERIPHERAL_GET_PARAM
                    | PERIPHERAL_SET_PARAM
                    | PERIPHERAL_SET_EXTENDED_PARAM
            ) || within(id, LE_AUDIO_IDS_TABLE_TWO)
        }
    }
}

fn system_set_on_the_list(generation: Generation, payload: &[u8]) -> bool {
    match payload.get(1).copied() {
        Some(SYSTEM_RESET_SETTINGS | SYSTEM_TAP_TEST_MODE) => true,
        Some(SYSTEM_VOICE_ASSISTANT_V2_OR_AUTO_OFF_V1) => {
            generation == Generation::V2
                || payload.len() != AUTO_OFF_V1_SET_BYTES
                || payload[2] != AUTO_OFF_V1_ELEMENTS
        }
        _ => false,
    }
}

fn has_a_sent_shape(generation: Generation, table: Table, payload: &[u8]) -> bool {
    sent_by(generation).iter().any(|shape| {
        shape.table == table
            && payload.starts_with(shape.starts)
            && (shape.least..=shape.most).contains(&payload.len())
    })
}

pub(super) fn sendable(
    generation: Generation,
    table: Table,
    payload: &[u8],
) -> Result<(), NeverSent> {
    let listed = on_the_list(generation, table, payload);
    if listed || !has_a_sent_shape(generation, table, payload) {
        Err(NeverSent(payload.to_vec()))
    } else {
        Ok(())
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    let mut frames = Frames::default();
    frames.received(bytes);
    let Some(frame) = frames.next() else {
        return true;
    };
    if frame::encoded(frame.kind, frame.seq, &frame.payload) != bytes {
        return true;
    }
    match frame.kind {
        Kind::Ack => !frame.payload.is_empty(),
        Kind::Data(table) => {
            let refused = |generation| sendable(generation, table, &frame.payload).is_err();
            GENERATIONS.into_iter().all(refused)
        }
    }
}

#[cfg(test)]
mod tests;
