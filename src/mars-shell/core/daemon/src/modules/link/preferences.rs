use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::linking::refused;
use super::service::Service;
use super::switches::on;
use crate::hub::Hub;
use crate::mailbox::{CANCELED, CmdError};
use crate::util::file_chooser::{self, AskingApp, PickArgs, PickMode};

pub(super) type Row = (bool, bool, String, String);

pub(super) const CHOOSE_FOLDER: &str = "link.choose_folder";
const DEFAULT_FOLDER: &str = "";
const CHOOSER_KEY: &str = "link.received";
const CHOOSER_TITLE: &str = "Save received files in";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Preferences {
    share_copies: bool,
    direct_wifi: bool,
    chosen_folder: String,
    usual_folder: String,
}

impl From<Row> for Preferences {
    fn from((share_copies, direct_wifi, chosen_folder, usual_folder): Row) -> Preferences {
        Preferences {
            share_copies,
            direct_wifi,
            chosen_folder,
            usual_folder,
        }
    }
}

impl Preferences {
    pub(super) fn json(&self) -> Value {
        json!({
            "share_copies": self.share_copies,
            "direct_wifi": self.direct_wifi,
            "chosen_folder": self.chosen_folder,
            "usual_folder": self.usual_folder,
        })
    }

    pub(super) fn folder(&self) -> &Path {
        let chosen = !self.chosen_folder.is_empty();
        Path::new(if chosen {
            &self.chosen_folder
        } else {
            &self.usual_folder
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    ShareCopies(bool),
    DirectWifi(bool),
    ChosenFolder,
    DefaultFolder,
}

pub(super) fn change_for(verb: &str, args: &Value) -> Option<Result<Change, CmdError>> {
    Some(match verb {
        "link.share_copies" => on(args).map(Change::ShareCopies),
        "link.direct_wifi" => on(args).map(Change::DirectWifi),
        CHOOSE_FOLDER => Ok(Change::ChosenFolder),
        "link.default_folder" => Ok(Change::DefaultFolder),
        _ => return None,
    })
}

pub(super) async fn change(
    service: &Service,
    hub: &Hub,
    change: Change,
    folder_now: &Path,
) -> Result<(), CmdError> {
    let done = match change {
        Change::ShareCopies(on) => service.set_shares_copies(on).await,
        Change::DirectWifi(on) => service.set_direct_wifi(on).await,
        Change::DefaultFolder => service.set_received_folder(DEFAULT_FOLDER).await,
        Change::ChosenFolder => match folder_chosen(hub, folder_now).await? {
            Some(folder) => service.set_received_folder(&folder.to_string_lossy()).await,
            None => Ok(()),
        },
    };
    done.map_err(|error| refused(&error))
}

async fn folder_chosen(hub: &Hub, folder_now: &Path) -> Result<Option<PathBuf>, CmdError> {
    let ask = PickArgs {
        mode: PickMode::Folder,
        app: AskingApp::settings(),
        key: Some(CHOOSER_KEY.to_string()),
        title: Some(CHOOSER_TITLE.to_string()),
        folder: folder_now.is_dir().then(|| folder_now.to_path_buf()),
        ..PickArgs::default()
    };
    match file_chooser::picked(hub, &ask).await {
        Ok(answer) => Ok(answer.paths.into_iter().next()),
        Err(error) if error.code == CANCELED => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_needs_on_and_the_folder_commands_need_nothing() {
        let change = |verb, args: Value| change_for(verb, &args).map(Result::ok);
        assert_eq!(
            change("link.share_copies", json!({"on": false})),
            Some(Some(Change::ShareCopies(false)))
        );
        assert_eq!(
            change("link.direct_wifi", json!({"on": true})),
            Some(Some(Change::DirectWifi(true)))
        );
        assert_eq!(change("link.direct_wifi", json!({})), Some(None));
        assert_eq!(
            change("link.default_folder", json!({})),
            Some(Some(Change::DefaultFolder))
        );
        assert_eq!(change("link.pair", json!({})), None);
    }
}
