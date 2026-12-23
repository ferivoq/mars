use serde_json::{Value, json};

use super::choice::Choice;
use super::devices::{self, Device};
use super::facts::Facts;

#[must_use]
pub(super) fn page(facts: &Facts) -> Value {
    let devices: Vec<Value> = devices::devices(facts)
        .iter()
        .map(Device::to_json)
        .collect();
    json!({
        "ready": true,
        "online": facts.online,
        "devices": devices,
    })
}

#[must_use]
pub(super) fn chosen(facts: &Facts, device_id: &str, choice_id: &str) -> Option<Choice> {
    devices::devices(facts)
        .into_iter()
        .find(|device| device.id == device_id)?
        .choices
        .into_iter()
        .find(|choice| choice.id == choice_id)
}
