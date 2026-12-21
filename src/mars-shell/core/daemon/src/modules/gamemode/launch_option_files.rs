use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::launch_options;
use super::launch_options::Wrapper;
use super::local_config::LocalConfig;
use super::steam_play::SavedChoices;
use super::steam_play::SteamPlay;
use crate::mailbox::CmdError;
use crate::util::atomic_file;
use crate::util::atomic_file::Link;
use crate::util::steam::installed;

const BACKUP_EXTENSION: &str = "vdf.mars-backup";
const STEAM_PLAY_FILE: &str = "config/config.vdf";
const SAVED_PROTON: &str = "config/config.vdf.mars-proton.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Counted {
    pub games: usize,
    pub with_mars_game: usize,
    pub ge_by_default: Option<bool>,
    pub can_restore_proton: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rewritten {
    pub games: usize,
    pub changed: usize,
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root.join("userdata"))
        .map(|accounts| {
            accounts
                .flatten()
                .map(|account| account.path().join("config/localconfig.vdf"))
                .filter(|file| file.is_file())
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

fn read<Config>(file: &Path, parse: fn(String) -> Option<Config>) -> Result<Config, CmdError> {
    let text = fs::read_to_string(file).map_err(|error| failed("reading", file, &error))?;
    parse(text).ok_or_else(|| {
        CmdError::new(
            "failed",
            format!("{} isn't a KeyValues file", file.display()),
        )
    })
}

fn steam_play(root: &Path) -> Option<Result<SteamPlay, CmdError>> {
    let file = root.join(STEAM_PLAY_FILE);
    file.is_file().then(|| read(&file, SteamPlay::parse))
}

fn failed(doing: &str, file: &Path, error: &io::Error) -> CmdError {
    CmdError::new("failed", format!("{doing} {}: {error}", file.display()))
}

#[must_use]
pub(super) fn counted(root: &Path, ge_proton: Option<&str>) -> Option<Counted> {
    if !root.is_dir() {
        return None;
    }
    let games = installed::launched_app_ids(root);
    let configs: Vec<LocalConfig> = files(root)
        .iter()
        .filter_map(|file| read(file, LocalConfig::parse).ok())
        .collect();
    let with_mars_game = games
        .iter()
        .filter(|app_id| {
            !configs.is_empty()
                && configs.iter().all(|config| {
                    config
                        .launch_options(app_id)
                        .is_some_and(launch_options::runs_mars_game)
                })
        })
        .count();
    let ge_by_default = ge_proton.and_then(|tool| {
        let config = steam_play(root)?.ok()?;
        Some(config.default_tool() == Some(tool))
    });
    Some(Counted {
        games: games.len(),
        with_mars_game,
        ge_by_default,
        can_restore_proton: root.join(SAVED_PROTON).is_file(),
    })
}

pub(super) fn rewrite(
    root: &Path,
    wrapper: Wrapper,
    ge_proton: Option<&str>,
) -> Result<Rewritten, CmdError> {
    let games = installed::launched_app_ids(root);
    let mut changes = Vec::new();
    for file in files(root) {
        let config = read(&file, LocalConfig::parse)?;
        let text = config.with(&games, wrapper);
        if text != config.text() {
            changes.push((file, text));
        }
    }
    let proton = proton_change(root, wrapper, ge_proton)?;
    for (file, text) in &changes {
        replace(file, text)?;
    }
    let changed = match proton {
        Some(change) => usize::from(change.apply(root)?),
        None => 0,
    };
    Ok(Rewritten {
        games: games.len(),
        changed: changes.len() + changed,
    })
}

struct ProtonChange {
    config: Option<String>,
    remember: Option<SavedChoices>,
}

fn saved_choices(file: &Path) -> Result<Option<SavedChoices>, CmdError> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed("reading", file, &error)),
    };
    let saved: SavedChoices =
        serde_json::from_slice(&bytes).map_err(|error| failed("reading", file, &error.into()))?;
    if !saved.valid() {
        return Err(CmdError::new(
            "failed",
            format!("Invalid Proton choices in {}", file.display()),
        ));
    }
    Ok(Some(saved))
}

fn proton_change(
    root: &Path,
    wrapper: Wrapper,
    ge_proton: Option<&str>,
) -> Result<Option<ProtonChange>, CmdError> {
    let file = root.join(SAVED_PROTON);
    match wrapper {
        Wrapper::Added => {
            let (Some(tool), Some(config)) = (ge_proton, steam_play(root)) else {
                return Ok(None);
            };
            let config = config?;
            let mut saved = saved_choices(&file)?.unwrap_or_default();
            let text = config.using(tool, &mut saved);
            Ok((text != config.text()).then_some(ProtonChange {
                config: Some(text),
                remember: Some(saved),
            }))
        }
        Wrapper::Removed => {
            let Some(saved) = saved_choices(&file)? else {
                return Ok(None);
            };
            let config = read(&root.join(STEAM_PLAY_FILE), SteamPlay::parse)?;
            let text = config.restored(&saved);
            Ok(Some(ProtonChange {
                config: (text != config.text()).then_some(text),
                remember: None,
            }))
        }
    }
}

impl ProtonChange {
    fn apply(&self, root: &Path) -> Result<bool, CmdError> {
        let file = root.join(SAVED_PROTON);
        if let Some(saved) = &self.remember {
            let bytes = serde_json::to_vec(saved).expect("only strings and flags are saved");
            atomic_file::write_atomically(&file, &bytes, Link::Replace)
                .map_err(|error| failed("saving", &file, &error))?;
        }
        if let Some(text) = &self.config {
            replace(&root.join(STEAM_PLAY_FILE), text)?;
        }
        if self.remember.is_none() {
            fs::remove_file(&file).map_err(|error| failed("removing", &file, &error))?;
        }
        Ok(self.config.is_some())
    }
}

fn replace(file: &Path, text: &str) -> Result<(), CmdError> {
    let backup = file.with_extension(BACKUP_EXTENSION);
    if !backup.exists() {
        fs::copy(file, &backup).map_err(|error| failed("backing up", file, &error))?;
    }
    atomic_file::write_atomically(file, text.as_bytes(), Link::Replace)
        .map_err(|error| failed("writing", file, &error))
}
