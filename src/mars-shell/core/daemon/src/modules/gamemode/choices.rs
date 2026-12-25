use serde_json::Value;
use serde_json::json;

use super::compat_tools;
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::Entry;
use crate::modules::theme::settings_file::GameModeSetting;
use crate::modules::theme::settings_file::HOLD_NOTIFICATIONS;
use crate::modules::theme::settings_file::KEEP_AWAKE;
use crate::modules::theme::settings_file::MUTE_CLICKS;
use crate::modules::theme::settings_file::PERFORMANCE_ON_BATTERY;
use crate::util;
use crate::util::installed_package;

const SWITCHES: [&str; 4] = [
    HOLD_NOTIFICATIONS,
    MUTE_CLICKS,
    KEEP_AWAKE,
    PERFORMANCE_ON_BATTERY,
];
const OVERLAY_PROGRAM: &str = "mangohud";
const STEAM_PACKAGE: &str = "steam";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Installed {
    pub(super) steam: bool,
    pub(super) upscaler: bool,
    pub(super) overlay: bool,
}

impl Installed {
    #[must_use]
    pub(super) fn on_this_machine() -> Installed {
        let sysroot = util::system_root();
        let packages =
            installed_package::local_database(&installed_package::pacman_database(&sysroot));
        Installed {
            steam: installed_package::is_installed(&packages, STEAM_PACKAGE),
            upscaler: compat_tools::ge_is_installed(&sysroot),
            overlay: util::which(OVERLAY_PROGRAM).is_some(),
        }
    }
}

pub(super) fn entries(args: &Value) -> Result<Vec<(&'static str, Entry)>, CmdError> {
    let mut entries = Vec::new();
    for key in SWITCHES {
        match args.get(key) {
            None => {}
            Some(Value::Bool(on)) => entries.push((key, Entry::Flag(*on))),
            Some(_) => return Err(CmdError::bad_request(format!("{key}: true or false"))),
        }
    }
    Ok(entries)
}

#[must_use]
pub(super) fn state(choices: &GameModeSetting, game: Option<&str>, installed: Installed) -> Value {
    let on = game.is_some();
    json!({
        "on": on,
        "game": game,
        "holds_notifications": on && choices.hold_notifications,
        "mutes_clicks": on && choices.mute_clicks,
        "performance": on && choices.performance_on_battery,
        "choices": {
            HOLD_NOTIFICATIONS: choices.hold_notifications,
            MUTE_CLICKS: choices.mute_clicks,
            KEEP_AWAKE: choices.keep_awake,
            PERFORMANCE_ON_BATTERY: choices.performance_on_battery,
        },
        "upscaler_installed": installed.upscaler,
        "overlay_installed": installed.overlay,
        "steam_installed": installed.steam,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_up_only_while_a_game_is_focused_and_its_switch_is_on() {
        let choices = GameModeSetting {
            mute_clicks: false,
            ..GameModeSetting::default()
        };
        let idle = state(&choices, None, Installed::default());
        assert_eq!(idle["on"], false);
        assert_eq!(idle["game"], Value::Null);
        assert_eq!(idle["holds_notifications"], false);
        assert_eq!(idle["choices"]["hold_notifications"], true);

        let playing = state(&choices, Some("Half-Life"), Installed::default());
        assert_eq!(playing["game"], "Half-Life");
        assert_eq!(playing["holds_notifications"], true);
        assert_eq!(playing["mutes_clicks"], false);
        assert_eq!(playing["performance"], false);
    }

    #[test]
    fn a_change_names_switches() {
        assert_eq!(
            entries(&json!({"keep_awake": true, "upscale": "off"})).unwrap(),
            [(KEEP_AWAKE, Entry::Flag(true))]
        );
        let refused = entries(&json!({"mute_clicks": "yes"})).unwrap_err();
        assert_eq!(refused.code, "bad_request");
    }
}
