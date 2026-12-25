use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::view::DEVICE;
use crate::util::py;

const CLASSIC_BEARER: &str = "org.bluez.Bearer.BREDR1";
const CLASSIC_AUDIO_SERVICES: [&str; 2] = [
    "0000110b-0000-1000-8000-00805f9b34fb",
    "0000111e-0000-1000-8000-00805f9b34fb",
];
const LE_AUDIO_SERVICES: [&str; 3] = [
    "0000184e-0000-1000-8000-00805f9b34fb",
    "0000184f-0000-1000-8000-00805f9b34fb",
    "00001850-0000-1000-8000-00805f9b34fb",
];

#[must_use]
pub(super) fn connected(interfaces: &BTreeMap<String, Map<String, Value>>) -> bool {
    let Some(device) = interfaces.get(DEVICE) else {
        return false;
    };
    let paired_classic_bearer = interfaces
        .get(CLASSIC_BEARER)
        .filter(|bearer| py::truthy_opt(bearer.get("Paired")));
    let link = match paired_classic_bearer {
        Some(bearer) if plays_over_classic_only(device) => bearer,
        _ => device,
    };
    py::truthy_opt(link.get("Connected"))
}

fn plays_over_classic_only(device: &Map<String, Value>) -> bool {
    lists_any(device, &CLASSIC_AUDIO_SERVICES) && !lists_any(device, &LE_AUDIO_SERVICES)
}

fn lists_any(device: &Map<String, Value>, services: &[&str]) -> bool {
    device
        .get("UUIDs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|listed| {
            services
                .iter()
                .any(|service| listed.eq_ignore_ascii_case(service))
        })
}
