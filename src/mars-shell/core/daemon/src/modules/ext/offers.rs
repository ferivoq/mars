use std::collections::BTreeSet;
use std::convert::Infallible;
use std::future;
use std::io;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::task;

use crate::hub::{Follower, Hub};
use crate::mailbox::{Cmd, CmdError};
use crate::util::offered_record::{self, OfferedRecord};
use crate::util::xdg;

use super::manifest::Manifest;
use super::own_devices::{self, ConnectedDevice};

pub(super) const ANSWERED: &str = "ext.offer_answered";
const RECORD: &str = "mars/bluetooth-extension-offered";
const APP: &str = "Bluetooth";
const ICON: &str = "bluetooth-symbolic";
const KEY_PREFIX: &str = "mars-bluetooth-extension-";
const BODY: &str = "Get its extension to change its settings here.";
const BODY_CLICK: &str = "default";
const GET: &str = "get";
const GET_LABEL: &str = "Get";
const UI_CHANNEL: &str = "ui";
const OPEN_PANEL: &str = "ui.open";
const BLUETOOTH_PANEL: &str = "bluetooth";

pub(super) struct Offers {
    hub: Hub,
    installed: BTreeSet<String>,
    record: OfferedRecord,
    changes: Follower,
}

impl Offers {
    #[must_use]
    pub(super) fn new(hub: &Hub, installed: &[Arc<Manifest>], record: OfferedRecord) -> Offers {
        Offers {
            hub: hub.clone(),
            installed: installed
                .iter()
                .map(|manifest| manifest.id.clone())
                .collect(),
            record,
            changes: hub.follow(&[own_devices::TOPIC]),
        }
    }

    pub(super) async fn run(mut self) -> Infallible {
        let mut offered = match offered_before(self.record.clone()).await {
            Ok(offered) => offered,
            Err(error) => {
                log::warn!("extensions: offering none: {error}");
                drop(self);
                return future::pending().await;
            }
        };
        loop {
            self.offer_unoffered(&mut offered).await;
            self.changes.changed_topics().await;
        }
    }

    async fn offer_unoffered(&self, offered: &mut BTreeSet<String>) {
        let unoffered: Vec<ConnectedDevice> = own_devices::connected_devices(&self.hub)
            .into_iter()
            .filter(|device| !self.installed.contains(&device.extension))
            .filter(|device| !offered.contains(&device.address))
            .collect();
        for device in unoffered {
            let offering = format!(
                "extensions: offering {} for {}",
                device.extension, device.product
            );
            if !offered_record::note_posted(&self.hub, offer_note(&device), &offering).await {
                continue;
            }
            let before = offered.clone();
            offered.insert(device.address);
            if let Err(error) = remembered(self.record.clone(), before, offered.clone()).await {
                log::warn!(
                    "extensions: remembering the offer in {}: {error}",
                    self.record.path().display()
                );
            }
        }
    }
}

#[must_use]
pub(super) fn record() -> OfferedRecord {
    OfferedRecord::at(xdg::state().join(RECORD))
}

pub(super) fn answered(hub: &Hub, cmd: Cmd) {
    match cmd.args.get("key").and_then(Value::as_str) {
        Some(BODY_CLICK | GET) => {
            hub.emit(
                UI_CHANNEL,
                OPEN_PANEL,
                json!({"panel": BLUETOOTH_PANEL, "args": []}),
            );
            cmd.reply.ok(json!({}));
        }
        _ => cmd
            .reply
            .err(CmdError::bad_request("key: default or get".to_string())),
    }
}

fn offer_note(device: &ConnectedDevice) -> Value {
    json!({
        "app": APP,
        "summary": format!("Controls for {}", device.product),
        "body": BODY,
        "icon": ICON,
        "key": format!("{KEY_PREFIX}{}", device.extension),
        "actions": [[BODY_CLICK, GET_LABEL], [GET, GET_LABEL]],
        "answer_to": ANSWERED,
    })
}

async fn offered_before(record: OfferedRecord) -> anyhow::Result<BTreeSet<String>> {
    Ok(task::spawn_blocking(move || record.read()).await??)
}

async fn remembered(
    record: OfferedRecord,
    before: BTreeSet<String>,
    offered: BTreeSet<String>,
) -> io::Result<()> {
    task::spawn_blocking(move || record.remember(&before, &offered)).await?
}
