use std::time::Duration;

use serde_json::Value;
use tokio::time;
use tokio::time::Instant;

use crate::hub::{Follower, Hub};
use crate::mailbox::CmdError;

use super::manifest::Manifest;

pub(super) const TOPIC: &str = "bluetooth.devices";
pub(super) const DEVICE_GONE_GRACE: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ConnectedDevice {
    pub id: String,
    pub address: String,
    pub product: String,
    pub extension: String,
}

pub(super) struct OwnDevices {
    hub: Hub,
    extension: String,
    changes: Follower,
    none_since: Option<Instant>,
}

impl OwnDevices {
    #[must_use]
    pub(super) fn following(hub: &Hub, extension: &str) -> OwnDevices {
        let changes = hub.follow(&[TOPIC]);
        OwnDevices {
            hub: hub.clone(),
            extension: extension.to_string(),
            changes,
            none_since: (!any_connected(hub, extension)).then(Instant::now),
        }
    }

    #[must_use]
    pub(super) fn any_connected(&self) -> bool {
        self.none_since.is_none()
    }

    pub(super) fn any_connected_now(&mut self) -> bool {
        self.none_since = if any_connected(&self.hub, &self.extension) {
            None
        } else {
            Some(self.none_since.unwrap_or_else(Instant::now))
        };
        self.any_connected()
    }

    pub(super) async fn connected(&mut self) {
        while !self.any_connected() {
            self.changed().await;
        }
    }

    pub(super) async fn gone(&mut self) {
        loop {
            let Some(none_since) = self.none_since else {
                self.changed().await;
                continue;
            };
            let grace_ends = none_since + DEVICE_GONE_GRACE;
            if time::timeout_at(grace_ends, self.changed()).await.is_err() {
                return;
            }
        }
    }

    async fn changed(&mut self) {
        self.changes.changed_topics().await;
        self.any_connected_now();
    }
}

pub(super) async fn none_connected(devices: Option<&mut OwnDevices>) {
    match devices {
        Some(devices) => devices.gone().await,
        None => std::future::pending().await,
    }
}

#[must_use]
pub(super) fn connected_devices(hub: &Hub) -> Vec<ConnectedDevice> {
    let rows = hub.published(TOPIC);
    rows.as_ref()
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(connected_device).collect())
        .unwrap_or_default()
}

#[must_use]
pub(super) fn rows_of(devices: Value, extension: &str) -> Value {
    match devices {
        Value::Array(rows) => rows
            .into_iter()
            .filter(|row| extension_of(row) == Some(extension))
            .collect(),
        _ => Value::Null,
    }
}

#[must_use]
pub(super) fn none_of(manifest: &Manifest) -> CmdError {
    CmdError::unavailable(format!("{} has no device connected", manifest.name))
}

fn any_connected(hub: &Hub, extension: &str) -> bool {
    connected_devices(hub)
        .iter()
        .any(|device| device.extension == extension)
}

fn connected_device(row: &Value) -> Option<ConnectedDevice> {
    let is = |way: &str| row.get(way).and_then(Value::as_bool) == Some(true);
    if !is("connected") && !is("wired") {
        return None;
    }
    Some(ConnectedDevice {
        id: row.get("id")?.as_str()?.to_string(),
        address: row.get("address")?.as_str()?.to_string(),
        product: row.get("product")?.get("name")?.as_str()?.to_string(),
        extension: extension_of(row)?.to_string(),
    })
}

fn extension_of(row: &Value) -> Option<&str> {
    row.get("product")?.get("extension")?.as_str()
}
