use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::local_config::LocalConfig;
use super::steam_play::SteamPlay;
use crate::mailbox::CmdError;
use crate::util::atomic_file::Link;
use crate::util::atomic_file::write_atomically;

const BACKUP_EXTENSION: &str = "vdf.mars-backup";
const STEAM_PLAY_FILE: &str = "config/config.vdf";

pub(super) struct Rewrite {
    file: PathBuf,
    text: String,
}

fn failed(doing: &str, file: &Path, error: &io::Error) -> CmdError {
    CmdError::new("failed", format!("{doing} {}: {error}", file.display()))
}

fn read<Config>(file: &Path, parse: fn(String) -> Option<Config>) -> Result<Config, CmdError> {
    let unread = |why: String| {
        log::warn!("gamemode: reading {}: {why}", file.display());
        CmdError::new(
            "failed",
            "Steam's settings can't be read. Open Steam once, then try again.".into(),
        )
    };
    let text = fs::read_to_string(file).map_err(|error| unread(error.to_string()))?;
    parse(text).ok_or_else(|| unread("not the KeyValues file it should be".into()))
}

fn local_config_files(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|account| account.path().join("config/localconfig.vdf"))
        .filter(|file| file.is_file())
        .collect();
    found.sort();
    found
}

#[must_use]
pub(super) fn readable_local_configs(root: &Path) -> Vec<LocalConfig> {
    local_config_files(root)
        .iter()
        .filter_map(|file| read(file, LocalConfig::parse).ok())
        .filter(LocalConfig::has_games)
        .collect()
}

pub(super) fn steam_play(root: &Path) -> Result<SteamPlay, CmdError> {
    read(&root.join(STEAM_PLAY_FILE), SteamPlay::parse)
}

pub(super) fn games_set_up(root: &Path, games: &[String]) -> Result<Vec<Rewrite>, CmdError> {
    let mut rewrites = Vec::new();
    for file in local_config_files(root) {
        let config = read(&file, LocalConfig::parse)?;
        let text = config.with_mars_game(games);
        if text != config.text() {
            rewrites.push(Rewrite { file, text });
        }
    }
    Ok(rewrites)
}

pub(super) fn steam_play_rewrite(
    root: &Path,
    change: impl FnOnce(&SteamPlay) -> String,
) -> Result<Option<Rewrite>, CmdError> {
    let config = steam_play(root)?;
    let text = change(&config);
    Ok((text != config.text()).then(|| Rewrite {
        file: root.join(STEAM_PLAY_FILE),
        text,
    }))
}

impl Rewrite {
    pub(super) fn write(&self) -> Result<(), CmdError> {
        let file = &self.file;
        let backup = file.with_extension(BACKUP_EXTENSION);
        if !backup.exists() {
            let before = fs::read(file).map_err(|error| failed("reading", file, &error))?;
            write_atomically(&backup, &before, Link::Replace)
                .map_err(|error| failed("backing up", file, &error))?;
        }
        write_atomically(file, self.text.as_bytes(), Link::WriteTarget)
            .map_err(|error| failed("writing", file, &error))
    }
}
