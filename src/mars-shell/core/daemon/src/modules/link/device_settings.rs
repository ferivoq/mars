use serde_json::Value;

use super::devices;
use super::linking::{UNKNOWN_DEVICE, refused};
use super::service::Service;
use super::switches::on;
use crate::mailbox::CmdError;

const NAME_NEEDED: &str = "name: the device's new name, or \"\" for its own";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DeviceSetting {
    OpensLinks(bool),
    ShowsNotifications(bool),
    Name(String),
}

pub(super) fn setting_for(verb: &str, args: &Value) -> Option<Result<DeviceSetting, CmdError>> {
    Some(match verb {
        "link.open_links" => on(args).map(DeviceSetting::OpensLinks),
        "link.notifications" => on(args).map(DeviceSetting::ShowsNotifications),
        "link.rename" => name(args).map(DeviceSetting::Name),
        _ => return None,
    })
}

fn name(args: &Value) -> Result<String, CmdError> {
    args.get("name")
        .and_then(Value::as_str)
        .map(|name| name.trim().to_string())
        .ok_or_else(|| CmdError::bad_request(NAME_NEEDED.into()))
}

pub(super) async fn set(
    service: &Service,
    key: &str,
    setting: DeviceSetting,
) -> Result<Vec<devices::Row>, CmdError> {
    let paired = match setting {
        DeviceSetting::OpensLinks(on) => service.set_opens_links(key, on).await,
        DeviceSetting::ShowsNotifications(on) => service.set_shows_notifications(key, on).await,
        DeviceSetting::Name(name) => service.rename(key, &name).await,
    };
    if !paired.map_err(|error| refused(&error))? {
        return Err(CmdError::not_found(UNKNOWN_DEVICE.into()));
    }
    service.devices().await.map_err(|error| refused(&error))
}
