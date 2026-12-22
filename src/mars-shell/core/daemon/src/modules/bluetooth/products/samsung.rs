use std::ops::Range;

use serde_json::{Map, Value};

use super::advert::{self, Advert, PairingFrame, Scheme};
use crate::modules::bluetooth::view::AddressKind;

const COMPANY: u16 = 0x0075;
const SERVICE: &str = "a7a473e9-19c6-491b-aea6-7ea92b8f043a";
const PAIRED_SERVICE_BEFORE_MODEL: &str = "d908aab5-7a90-4cbe-8641-86a553db";
const STATUS_FRAME_STARTS_WITH: [u8; 2] = [0x42, 0x09];
const MODEL_IN_SERVICE_DATA: Range<usize> = 0..2;
const PAIR_TAG_IN_SERVICE_DATA: Range<usize> = 2..4;
const MODEL_IN_STATUS_FRAME: Range<usize> = 12..14;
const MODEL_IN_PAIRING_FRAME: Range<usize> = 28..30;

pub(super) const PAIRING_FRAME: PairingFrame = PairingFrame {
    company: COMPANY,
    starts_with: &[0x02, 0x09],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PairTag([u8; 2]);

impl PairTag {
    #[must_use]
    pub(crate) fn ends(self, address: &str) -> bool {
        let mut octets_from_the_end = address
            .rsplit(':')
            .map(|octet| u8::from_str_radix(octet, advert::HEX).ok());
        let last_two = [
            octets_from_the_end.next().flatten(),
            octets_from_the_end.next().flatten(),
        ];
        last_two == self.0.map(Some)
    }
}

pub(super) fn decoded(device: &Map<String, Value>, sent_from: AddressKind) -> Option<Advert> {
    let service_data = advert::service_data(device, SERVICE).unwrap_or_default();
    let frame = advert::manufacturer_data(device, COMPANY).unwrap_or_default();
    let model = two_bytes(&service_data, MODEL_IN_SERVICE_DATA)
        .or_else(|| model_in_frame(&frame))
        .map(u16::from_be_bytes)
        .or_else(|| model_in_paired_service(device))?;
    Some(Advert {
        key: Scheme::Samsung.key(u32::from(model)),
        pairing_mode: sent_in_pairing_mode(&frame, sent_from),
        pair: two_bytes(&service_data, PAIR_TAG_IN_SERVICE_DATA).map(PairTag),
    })
}

fn sent_in_pairing_mode(frame: &[u8], sent_from: AddressKind) -> bool {
    PAIRING_FRAME.starts(frame) && sent_from == AddressKind::Public
}

fn model_in_frame(frame: &[u8]) -> Option<[u8; 2]> {
    if frame.starts_with(&STATUS_FRAME_STARTS_WITH) {
        return two_bytes(frame, MODEL_IN_STATUS_FRAME);
    }
    if PAIRING_FRAME.starts(frame) {
        return two_bytes(frame, MODEL_IN_PAIRING_FRAME);
    }
    None
}

fn model_in_paired_service(device: &Map<String, Value>) -> Option<u16> {
    device
        .get("UUIDs")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .find_map(|uuid| uuid.strip_prefix(PAIRED_SERVICE_BEFORE_MODEL))
        .and_then(|model| u16::from_str_radix(model, advert::HEX).ok())
}

fn two_bytes(data: &[u8], at: Range<usize>) -> Option<[u8; 2]> {
    data.get(at)?.try_into().ok()
}
