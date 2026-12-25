use serde_json::{Map, Value};

use super::advert::{self, Advert, PairingFrame, Scheme};

const COMPANY: u16 = 0x004c;
const PROXIMITY_PAIRING: u8 = 0x07;
const GENUINE_LENGTH_BYTES: u8 = 0x19;
const PAIRING_MODE_PREFIX: u8 = 0x00;
const STATUS_PREFIX: u8 = 0x01;
const RECORD_HEADER_BYTES: usize = 2;
const PREFIX_AND_MODEL_BYTES: usize = 3;

pub(super) const PAIRING_FRAME: PairingFrame = PairingFrame {
    company: COMPANY,
    starts_with: &[PROXIMITY_PAIRING, GENUINE_LENGTH_BYTES, PAIRING_MODE_PREFIX],
};

pub(super) fn decoded(device: &Map<String, Value>) -> Option<Advert> {
    let records = advert::manufacturer_data(device, COMPANY)?;
    let payload = proximity_pairing(&records)?;
    let &[prefix, model_low, model_high] = payload.first_chunk::<PREFIX_AND_MODEL_BYTES>()?;
    if !matches!(prefix, PAIRING_MODE_PREFIX | STATUS_PREFIX) {
        return None;
    }
    Some(Advert {
        key: Scheme::Apple.key(u32::from(u16::from_le_bytes([model_low, model_high]))),
        pairing_mode: PAIRING_FRAME.starts(&records),
        pair: None,
    })
}

fn proximity_pairing(mut records: &[u8]) -> Option<&[u8]> {
    loop {
        let (&[kind, length], rest) = records.split_first_chunk::<RECORD_HEADER_BYTES>()?;
        let (payload, later_records) = rest.split_at_checked(usize::from(length))?;
        if kind == PROXIMITY_PAIRING {
            return (length == GENUINE_LENGTH_BYTES).then_some(payload);
        }
        records = later_records;
    }
}
