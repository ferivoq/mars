use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::util::process_stat;
use crate::util::process_stat::ProcessStat;
use crate::util::system_root;

const STEAM_LAUNCH_WORD: &str = "SteamLaunch";
const APP_ID_WORD: &str = "AppId=";
const OF_NO_APP: &str = "0";
const STEAM_PROGRAM: &str = "steam";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SteamProcesses {
    pub steam: bool,
    pub a_game: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Launch {
    pub app_id: String,
    pub pid: u32,
}

#[must_use]
pub(super) fn proc_folder() -> PathBuf {
    system_root().join("proc")
}

#[must_use]
pub(super) fn stat_of(proc: &Path, pid: u32) -> Option<ProcessStat> {
    let stat = fs::read_to_string(proc.join(pid.to_string()).join("stat")).ok()?;
    process_stat::parsed(&stat)
}

#[must_use]
pub(super) fn launch_by(proc: &Path, pid: u32) -> Option<Launch> {
    let line = fs::read(proc.join(pid.to_string()).join("cmdline")).ok()?;
    let mut words = line.split(|&byte| byte == 0);
    words.find(|word| *word == STEAM_LAUNCH_WORD.as_bytes())?;
    let app_id = words
        .find_map(|word| str::from_utf8(word).ok()?.strip_prefix(APP_ID_WORD))
        .unwrap_or(OF_NO_APP);
    Some(Launch {
        app_id: app_id.to_string(),
        pid,
    })
}

fn pids(proc: &Path) -> impl Iterator<Item = u32> {
    fs::read_dir(proc)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|process| process.file_name().to_str()?.parse().ok())
}

#[must_use]
pub(super) fn launches(proc: &Path) -> Vec<Launch> {
    pids(proc).filter_map(|pid| launch_by(proc, pid)).collect()
}

#[must_use]
pub(super) fn descendants(proc: &Path, ancestor: u32) -> Vec<u32> {
    let parents: Vec<(u32, u32)> = pids(proc)
        .filter_map(|pid| Some((pid, stat_of(proc, pid)?.parent)))
        .collect();
    let mut found = vec![ancestor];
    let mut looked_at = 0;
    while let Some(&parent) = found.get(looked_at) {
        let children = parents.iter().filter(|(_, its)| *its == parent);
        found.extend(children.map(|(pid, _)| *pid));
        looked_at += 1;
    }
    found.split_off(1)
}

fn is_steam(process: &Path) -> bool {
    fs::read_to_string(process.join("comm")).is_ok_and(|name| name.trim_end() == STEAM_PROGRAM)
}

#[must_use]
pub(super) fn running(proc: &Path) -> SteamProcesses {
    let mut found = SteamProcesses::default();
    for pid in pids(proc) {
        found.steam |= is_steam(&proc.join(pid.to_string()));
        found.a_game |= launch_by(proc, pid).is_some();
    }
    found
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn proc_with(name: &str, processes: &[(u32, &str, &str)]) -> PathBuf {
        let proc = env::temp_dir().join(format!("mars-core-processes-{}-{name}", process::id()));
        if proc.exists() {
            fs::remove_dir_all(&proc).unwrap();
        }
        fs::create_dir_all(proc.join("self")).unwrap();
        for (pid, program, command_line) in processes {
            let folder = proc.join(pid.to_string());
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("comm"), format!("{program}\n")).unwrap();
            fs::write(folder.join("cmdline"), command_line.replace(' ', "\0")).unwrap();
        }
        proc
    }

    #[test]
    fn steam_and_a_game_it_launched_are_told_apart() {
        let steam_alone = proc_with(
            "steam",
            &[
                (900, "steam", "/s/ubuntu12_32/steam -silent"),
                (901, "steamwebhelper", "x"),
            ],
        );
        assert_eq!(
            running(&steam_alone),
            SteamProcesses {
                steam: true,
                a_game: false
            }
        );
        let playing = proc_with(
            "playing",
            &[
                (900, "steam", "steam"),
                (1000, "reaper", "/s/reaper SteamLaunch AppId=70 -- /s/hl"),
            ],
        );
        assert_eq!(
            running(&playing),
            SteamProcesses {
                steam: true,
                a_game: true
            }
        );
        let neither = proc_with("neither", &[(3000, "steam.sh", "bash steam.sh")]);
        assert_eq!(running(&neither), SteamProcesses::default());
        for proc in [steam_alone, playing, neither] {
            fs::remove_dir_all(proc).unwrap();
        }
    }

    #[test]
    fn a_launch_names_its_app_and_everything_below_it() {
        let proc = proc_with(
            "launch",
            &[
                (900, "steam", "steam"),
                (1000, "reaper", "/s/reaper SteamLaunch AppId=70 -- /s/hl"),
                (1001, "hl", "/s/hl"),
                (1002, "hl", "/s/hl -child"),
                (3000, "zen", "zen"),
            ],
        );
        for (pid, parent) in [(900, 1), (1000, 900), (1001, 1000), (1002, 1001), (3000, 1)] {
            fs::write(
                proc.join(format!("{pid}/stat")),
                format!("{pid} (x) S {parent} {}", "0 ".repeat(18)),
            )
            .unwrap();
        }
        assert_eq!(
            launches(&proc),
            [Launch {
                app_id: "70".into(),
                pid: 1000
            }]
        );
        assert_eq!(descendants(&proc, 1000), [1001, 1002]);
        fs::remove_dir_all(proc).unwrap();
    }
}
