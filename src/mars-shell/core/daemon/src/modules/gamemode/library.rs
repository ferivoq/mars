use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;

use super::compat_tools::CompatTools;
use super::covers;
use super::launch_options;
use super::picture;
use super::steam_files;
use super::steam_play::For;
use super::steam_play::SteamPlay;
use crate::modules::theme::settings_file::GameModeSetting;
use crate::util::steam::app_info;
use crate::util::steam::app_info::AppInfo;
use crate::util::steam::installed;
use crate::util::steam::installed::Manifest;

const OFFERS_THE_PROTONS: &str = "891390";
const MARKS: [char; 3] = ['™', '®', '©'];

struct Game {
    app_id: String,
    name: String,
    last_played: Option<f64>,
    cover: Option<PathBuf>,
    linux_build: bool,
    set_up: bool,
    pinned: Option<String>,
}

pub(super) struct Library {
    games: Vec<Game>,
    tools: Value,
    default_tool: Option<String>,
    steam_has_run: bool,
}

#[must_use]
pub(super) fn plain_name(name: &str) -> String {
    let unmarked = name.replace(MARKS, " ");
    let words: Vec<&str> = unmarked.split_whitespace().collect();
    words.join(" ").replace(" :", ":")
}

pub(super) fn tools_in(root: &Path, sysroot: &Path) -> CompatTools {
    let manifests = installed::manifests(root);
    let apps = manifests.iter().map(|app| app.app_id.as_str()).collect();
    tools_of(root, sysroot, &app_info::of_every_app(root), &apps)
}

fn tools_of(
    root: &Path,
    sysroot: &Path,
    info_by_app: &HashMap<String, AppInfo>,
    installed_apps: &HashSet<&str>,
) -> CompatTools {
    let none = BTreeMap::new();
    let offered = info_by_app
        .get(OFFERS_THE_PROTONS)
        .map_or(&none, |info| &info.compat_tools);
    CompatTools::installed(root, sysroot, offered, installed_apps)
}

impl Library {
    #[must_use]
    pub(super) fn read(root: &Path, sysroot: &Path) -> Library {
        let info_by_app = app_info::of_every_app(root);
        let mut manifests = installed::manifests(root);
        let apps = manifests.iter().map(|app| app.app_id.as_str()).collect();
        let tools = tools_of(root, sysroot, &info_by_app, &apps);
        manifests.retain(|app| installed::is_launched(&app.name, info_by_app.get(&app.app_id)));
        manifests.sort_by_cached_key(|app| app.name.to_lowercase());
        manifests.sort_by(|a, b| {
            let played = |app: &Manifest| app.last_played.unwrap_or(0.0);
            played(b).total_cmp(&played(a))
        });
        let configs = steam_files::readable_local_configs(root);
        let steam_play = steam_files::steam_play(root).ok();
        let tool_for = |whom: For<'_>| {
            steam_play
                .as_ref()
                .and_then(|config: &SteamPlay| config.tool_for(whom))
                .and_then(|name| tools.key_of(name))
        };
        let games = manifests
            .iter()
            .map(|app| Game {
                name: plain_name(&app.name),
                last_played: app.last_played,
                cover: covers::of(root, &app.app_id),
                linux_build: info_by_app
                    .get(&app.app_id)
                    .is_some_and(AppInfo::has_a_linux_build),
                set_up: !configs.is_empty()
                    && configs.iter().all(|config| {
                        config
                            .launch_options(&app.app_id)
                            .is_some_and(launch_options::runs_mars_game)
                    }),
                pinned: tool_for(For::Game(&app.app_id)),
                app_id: app.app_id.clone(),
            })
            .collect();
        Library {
            games,
            default_tool: tool_for(For::EveryOtherGame),
            tools: tools.state(),
            steam_has_run: steam_play.is_some(),
        }
    }

    #[must_use]
    pub(super) fn games(&self, settings: &GameModeSetting) -> Value {
        self.games
            .iter()
            .map(|game| {
                json!({
                    "id": game.app_id,
                    "name": game.name,
                    "last_played": game.last_played,
                    "cover": game.cover,
                    "linux_build": game.linux_build,
                    "set_up": game.set_up,
                    "pinned": game.pinned,
                    "own": settings.own_by_app.get(&game.app_id).copied().map(picture::json_of_own),
                })
            })
            .collect()
    }

    #[must_use]
    pub(super) fn tools(&self) -> &Value {
        &self.tools
    }

    #[must_use]
    pub(super) fn steam_has_run(&self) -> bool {
        self.steam_has_run
    }

    #[must_use]
    pub(super) fn default_tool(&self) -> Option<&str> {
        self.default_tool.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_its_marks_and_the_gaps_they_leave() {
        for (steams, shown) in [
            ("RACER™ : REMASTERED", "RACER: REMASTERED"),
            ("Moon Base® 2", "Moon Base 2"),
            ("Plain", "Plain"),
        ] {
            assert_eq!(plain_name(steams), shown);
        }
    }
}
