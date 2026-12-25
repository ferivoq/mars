use serde_json::{Map, Value};

use super::advert::{self, Advert, Scheme};

const SERVICE: &str = "0000fe2c-0000-1000-8000-00805f9b34fb";

pub(super) fn decoded(device: &Map<String, Value>) -> Option<Advert> {
    let model_id: [u8; 3] = advert::service_data(device, SERVICE)?.try_into().ok()?;
    let [high, middle, low] = model_id;
    Some(Advert {
        key: Scheme::FastPair.key(u32::from_be_bytes([0, high, middle, low])),
        pairing_mode: true,
        pair: None,
    })
}
