use serde_json::{Map, Value};

use super::apple;
use super::fast_pair;
use super::samsung::{self, PairTag};
use crate::modules::bluetooth::view::AddressKind;

const SERVICE_DATA: &str = "ServiceData";
const MANUFACTURER_DATA: &str = "ManufacturerData";
const SIXTEEN_BIT_KEY_PREFIX: &str = "0x";
const SIXTEEN_BIT_KEY_DIGITS: usize = 4;
pub(super) const HEX: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Scheme {
    FastPair,
    Samsung,
    Apple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ProductKey {
    pub scheme: Scheme,
    pub number: u32,
}

impl Scheme {
    pub(super) const ALL: [Scheme; 3] = [Scheme::FastPair, Scheme::Samsung, Scheme::Apple];

    #[must_use]
    pub(crate) fn key(self, number: u32) -> ProductKey {
        ProductKey {
            scheme: self,
            number,
        }
    }

    #[must_use]
    pub(super) fn index_name(self) -> &'static str {
        match self {
            Scheme::FastPair => "fastpair",
            Scheme::Samsung => "samsung",
            Scheme::Apple => "apple",
        }
    }

    #[must_use]
    pub(super) fn key_listed_as(self, text: &str) -> Option<ProductKey> {
        let number = match self {
            Scheme::FastPair => u32::from_str_radix(text, HEX).ok()?,
            Scheme::Samsung | Scheme::Apple => {
                let digits = text
                    .strip_prefix(SIXTEEN_BIT_KEY_PREFIX)
                    .filter(|digits| digits.len() == SIXTEEN_BIT_KEY_DIGITS)?;
                u32::from(u16::from_str_radix(digits, HEX).ok()?)
            }
        };
        Some(self.key(number))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Advert {
    pub key: ProductKey,
    pub pairing_mode: bool,
    pub pair: Option<PairTag>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PairingFrame {
    pub company: u16,
    pub starts_with: &'static [u8],
}

impl PairingFrame {
    #[must_use]
    pub(super) fn starts(self, manufacturer_data: &[u8]) -> bool {
        manufacturer_data.starts_with(self.starts_with)
    }
}

pub(crate) const PAIRING_FRAMES: [PairingFrame; 2] = [samsung::PAIRING_FRAME, apple::PAIRING_FRAME];

#[must_use]
pub(crate) fn adverts_of(device: &Map<String, Value>, sent_from: AddressKind) -> Vec<Advert> {
    [
        fast_pair::decoded(device),
        samsung::decoded(device, sent_from),
        apple::decoded(device),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(super) fn service_data(device: &Map<String, Value>, service: &str) -> Option<Vec<u8>> {
    bytes(device.get(SERVICE_DATA)?.get(service)?)
}

pub(super) fn manufacturer_data(device: &Map<String, Value>, company: u16) -> Option<Vec<u8>> {
    bytes(
        device
            .get(MANUFACTURER_DATA)?
            .get(company.to_string().as_str())?,
    )
}

fn bytes(value: &Value) -> Option<Vec<u8>> {
    value
        .as_array()?
        .iter()
        .map(|byte| u8::try_from(byte.as_u64()?).ok())
        .collect()
}
