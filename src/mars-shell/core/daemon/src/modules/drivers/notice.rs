use serde_json::{Value, json};

use super::trial_file::{OffReason, TrialStage};

pub(super) const ANSWERED: &str = "drivers.note_answered";
pub(super) const KEEP: &str = "keep";
pub(super) const GO_BACK: &str = "back";
pub(super) const KEY: &str = "mars-drivers-trial";
pub(super) const BODY_CLICK: &str = "default";
pub(super) const OPEN: &str = "open";
pub(super) const BACK_KEY: &str = "mars-drivers-back";
const OFFER_KEY_PREFIX: &str = "mars-drivers-offer-";
const OFFER_BODY: &str = "Settings > Drivers can install it.";
const OPEN_LABEL: &str = "Open";
const APP: &str = "Settings";
const ICON: &str = "com.marslinux.settings";
const CRITICAL_URGENCY: i64 = 2;

#[must_use]
pub(super) fn trial_note(stage: TrialStage) -> Option<Value> {
    let (summary, body, actions) = match stage {
        TrialStage::ToRestart => return None,
        TrialStage::Running => (
            "Trying NVIDIA's driver. Keep it?",
            "Keep it if everything looks right. Otherwise go back to the built-in driver.",
            json!([[KEEP, "Keep"], [GO_BACK, "Go back"]]),
        ),
        TrialStage::NotRunning => (
            "NVIDIA's driver didn't start",
            "Go back to remove it and use the built-in driver.",
            json!([[GO_BACK, "Go back"]]),
        ),
    };
    Some(json!({
        "app": APP,
        "summary": summary,
        "body": body,
        "icon": ICON,
        "key": KEY,
        "urgency": CRITICAL_URGENCY,
        "actions": actions,
        "answer_to": ANSWERED,
    }))
}

#[must_use]
pub(super) fn back_note(why: OffReason) -> Option<Value> {
    let body = match why {
        OffReason::Unkept => "NVIDIA's driver wasn't kept after the restart.",
        OffReason::SessionFailed => "The desktop couldn't start with NVIDIA's driver.",
        OffReason::NoModule | OffReason::ByHand => return None,
    };
    Some(json!({
        "app": APP,
        "summary": "Back on the built-in driver",
        "body": body,
        "icon": ICON,
        "key": BACK_KEY,
        "urgency": CRITICAL_URGENCY,
        "actions": [[BODY_CLICK, OPEN_LABEL], [OPEN, OPEN_LABEL]],
        "answer_to": ANSWERED,
    }))
}

#[must_use]
pub(super) fn offer_note(device_id: &str, device_name: &str) -> Value {
    json!({
        "app": APP,
        "summary": format!("A driver is available for your {device_name}"),
        "body": OFFER_BODY,
        "icon": ICON,
        "key": format!("{OFFER_KEY_PREFIX}{device_id}"),
        "actions": [[BODY_CLICK, OPEN_LABEL], [OPEN, OPEN_LABEL]],
        "answer_to": ANSWERED,
    })
}

#[must_use]
pub(super) fn answer(args: &Value) -> Option<&str> {
    args.get("key").and_then(Value::as_str)
}
