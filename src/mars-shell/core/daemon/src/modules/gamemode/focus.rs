use std::fs;
use std::path::Path;

use serde_json::Value;

use super::processes;
use super::processes::Launch;
use crate::util::steam::game;
use crate::util::steam::game::PROTON_CLASS_START;

const INIT: u32 = 1;
const ANCESTORS_LOOKED_AT: usize = 64;
const SET_BY_OTHER_LAUNCHERS: [&str; 2] = ["HEROIC_APP_NAME=", "LUTRIS_GAME_UUID="];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GameWindow {
    pub launch: Option<Launch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Focused {
    pub window: Option<String>,
    class: String,
    pid: Option<u32>,
    pub title: String,
}

impl Focused {
    #[must_use]
    pub(super) fn of(active: Option<&Value>) -> Focused {
        let text = |key: &str| {
            active
                .and_then(|window| window.get(key)?.as_str())
                .unwrap_or("")
                .to_string()
        };
        Focused {
            window: active
                .and_then(|window| window.get("window")?.as_str())
                .map(String::from),
            class: text("class"),
            pid: active
                .and_then(|window| window.get("pid")?.as_u64())
                .and_then(|pid| u32::try_from(pid).ok()),
            title: text("title"),
        }
    }

    #[must_use]
    pub(super) fn is_the_window_of(&self, other: &Focused) -> bool {
        self.window == other.window && self.class == other.class && self.pid == other.pid
    }

    #[must_use]
    pub(super) fn game(&self, proc: &Path) -> Option<GameWindow> {
        self.window.as_ref()?;
        if let Some(launch) = self.pid.and_then(|pid| launch_above(proc, pid)) {
            return Some(GameWindow {
                launch: Some(launch),
            });
        }
        let class = self.class.to_lowercase();
        if class.starts_with(PROTON_CLASS_START) {
            let launch = game::app_id_of_class(&class).and_then(|app_id| {
                processes::launches(proc)
                    .into_iter()
                    .find(|launch| launch.app_id == app_id)
            });
            return Some(GameWindow { launch });
        }
        self.pid
            .is_some_and(|pid| started_by_another_launcher(proc, pid))
            .then_some(GameWindow { launch: None })
    }
}

fn started_by_another_launcher(proc: &Path, pid: u32) -> bool {
    fs::read(proc.join(pid.to_string()).join("environ")).is_ok_and(|environment| {
        environment.split(|&byte| byte == 0).any(|variable| {
            SET_BY_OTHER_LAUNCHERS
                .iter()
                .any(|name| variable.starts_with(name.as_bytes()))
        })
    })
}

#[must_use]
fn launch_above(proc: &Path, pid: u32) -> Option<Launch> {
    let mut process = pid;
    for _ in 0..ANCESTORS_LOOKED_AT {
        if process <= INIT {
            return None;
        }
        if let Some(launch) = processes::launch_by(proc, process) {
            return Some(launch);
        }
        process = processes::stat_of(proc, process)?.parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::path::PathBuf;
    use std::process;

    use serde_json::json;

    use super::*;

    fn proc_with(name: &str, processes: &[(u32, u32, &str)]) -> PathBuf {
        let proc = env::temp_dir().join(format!("mars-core-gamemode-{}-{name}", process::id()));
        if proc.exists() {
            fs::remove_dir_all(&proc).unwrap();
        }
        for (pid, parent, command_line) in processes {
            let folder = proc.join(pid.to_string());
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("cmdline"), command_line.replace(' ', "\0")).unwrap();
            fs::write(
                folder.join("stat"),
                format!("{pid} (a (game) name) S {parent} {}", "0 ".repeat(18)),
            )
            .unwrap();
        }
        proc
    }

    fn window(class: &str, pid: u32) -> Focused {
        Focused::of(Some(
            &json!({"window": "0xabc", "class": class, "title": "A Game", "pid": pid}),
        ))
    }

    fn launch(window: &Focused, proc: &Path) -> Option<u32> {
        window.game(proc)?.launch.map(|launch| launch.pid)
    }

    #[test]
    fn a_proton_games_window_class_says_steam_started_it() {
        let proc = proc_with(
            "class",
            &[(1000, 900, "/s/reaper SteamLaunch AppId=374320 -- /s/x")],
        );
        assert_eq!(launch(&window("steam_app_374320", 4000), &proc), Some(1000));
        assert_eq!(
            window("steam_app_default", 4000).game(&proc),
            Some(GameWindow { launch: None })
        );
        assert_eq!(window("zen", 4000).game(&proc), None);
        fs::remove_dir_all(proc).unwrap();
    }

    #[test]
    fn a_window_whose_process_descends_from_a_steam_launch_is_a_game() {
        let proc = proc_with(
            "ancestry",
            &[
                (900, 1, "steam -silent"),
                (1000, 900, "/s/reaper SteamLaunch AppId=70 -- /s/wrapper"),
                (1001, 1000, "mars-game hl_linux"),
                (1002, 1001, "gamescope -f -- hl_linux"),
                (2000, 900, "steamwebhelper"),
                (3000, 1, "zen"),
            ],
        );
        assert_eq!(launch(&window("gamescope", 1002), &proc), Some(1000));
        assert_eq!(window("steam", 2000).game(&proc), None);
        assert_eq!(window("zen", 3000).game(&proc), None);
        assert_eq!(window("gone", 4242).game(&proc), None);
        fs::remove_dir_all(proc).unwrap();
    }

    #[test]
    fn a_game_another_launcher_started_is_a_game_but_not_steams() {
        let proc = proc_with("others", &[(50, 1, "/games/racer"), (60, 1, "zen")]);
        fs::write(
            proc.join("50/environ"),
            "HOME=/home/alice\0HEROIC_APP_NAME=racer\0",
        )
        .unwrap();
        fs::write(proc.join("60/environ"), "HOME=/home/alice\0").unwrap();
        assert_eq!(
            window("racer", 50).game(&proc),
            Some(GameWindow { launch: None })
        );
        assert_eq!(window("zen", 60).game(&proc), None);
        fs::remove_dir_all(proc).unwrap();
    }

    #[test]
    fn no_window_is_no_game() {
        let proc = proc_with("none", &[]);
        let nothing = Focused::of(Some(&json!({"window": null, "class": "steam_app_70"})));
        assert_eq!(nothing.game(&proc), None);
        assert_eq!(Focused::of(None).game(&proc), None);
    }

    #[test]
    fn a_new_title_is_still_the_same_window() {
        let before = window("steam_app_70", 5);
        let mut after = before.clone();
        after.title = "Paused".into();
        assert!(after.is_the_window_of(&before));
        assert!(!window("zen", 5).is_the_window_of(&before));
    }
}
