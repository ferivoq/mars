use serde_json::{Value, json};

use super::choice::Choice;
use super::devices::{self, Device};
use super::facts::Facts;
use crate::modules::about::hardware_fixes::HardwareFix;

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
        "laptop": facts.is_laptop,
        "fixes": fixes(&facts.fixes),
    })
}

fn fixes(installed: &[HardwareFix]) -> Vec<Value> {
    installed
        .iter()
        .map(|fix| json!({"id": fix.id, "part": fix.part, "summary": fix.summary}))
        .collect()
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
