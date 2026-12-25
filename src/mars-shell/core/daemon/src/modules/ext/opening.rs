use serde_json::{Value, json};

use crate::hub::Hub;
use crate::mailbox::CmdError;

use super::manifest::{Layer, Manifest};
use super::own_devices;

pub(super) const OPEN: &str = "ext.open";
const UI_CHANNEL: &str = "ui";
const OPEN_PANEL: &str = "ui.open";
const BLUETOOTH_PANEL: &str = "bluetooth";

pub(super) fn open_bluetooth(hub: &Hub, device: Option<&str>) {
    let args: Vec<&str> = device.into_iter().collect();
    open_panel(hub, BLUETOOTH_PANEL, &args);
}

pub(super) fn open(hub: &Hub, manifest: &Manifest) -> Result<Value, CmdError> {
    let panel = manifest
        .parts
        .iter()
        .find(|part| part.layer == Layer::Panel)
        .map(|part| manifest.part_surface(part));
    if let Some(panel) = panel {
        open_panel(hub, &panel, &[]);
        return Ok(json!({}));
    }
    if !manifest
        .parts
        .iter()
        .any(|part| part.layer == Layer::Device)
    {
        return Err(CmdError::bad_request(format!(
            "{} has nothing to open",
            manifest.name
        )));
    }
    let device = own_devices::connected_devices(hub)
        .into_iter()
        .find(|device| device.extension == manifest.id)
        .ok_or_else(|| own_devices::none_of(manifest))?;
    open_bluetooth(hub, Some(&device.id));
    Ok(json!({}))
}

fn open_panel(hub: &Hub, panel: &str, args: &[&str]) {
    hub.emit(
        UI_CHANNEL,
        OPEN_PANEL,
        json!({ "panel": panel, "args": args }),
    );
}
