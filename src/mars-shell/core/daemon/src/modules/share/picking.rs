use serde_json::{Value, json};
use tokio::time::Instant;

use super::offer::Offer;
use super::screens::Screens;
use super::workspaces::Shown;
use crate::mailbox::Reply;
use crate::util::requester::Requester;

pub(super) struct Picking {
    pub serial: u64,
    pub row: String,
    pub reply: Reply,
    pub offer: Offer,
    pub screens: Screens,
    pub before: Option<Shown>,
    pub began: Instant,
    pub named: bool,
}

#[must_use]
pub(super) fn asking_app(requester: Option<&Requester>) -> Value {
    requester.map_or(Value::Null, |requester| {
        json!({"app": requester.app, "icon": requester.icon, "process": requester.process})
    })
}
