use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use serde_json::json;
use tokio::task;
use tokio::task::JoinError;
use tokio::time;

use super::library;
use super::processes;
use super::processes::SteamProcesses;
use super::steam_files;
use super::steam_play::For;
use crate::mailbox::CmdError;
use crate::modules::spawn;
use crate::util::child_env::child_env;
use crate::util::steam::installed;
use crate::util::system_root;

pub(super) const TIMEOUT: Duration = Duration::from_secs(150);
const STEAM_CLOSES_WITHIN: Duration = Duration::from_mins(2);
const STEAM_EXIT_POLL: Duration = Duration::from_millis(250);
const STEAM: &str = "steam";
const SET_UP: &str = "set_up";
const RUN_WITH: &str = "run_with";
const TOOL: &str = "tool";
const GAME: &str = "game";

#[derive(Clone, Debug, PartialEq, Eq)]
struct RunWith {
    game: Option<String>,
    tool: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SteamChange {
    set_up: bool,
    run_with: Option<RunWith>,
}

pub(super) fn game_in(args: &Value) -> Result<Option<String>, CmdError> {
    match args.get(GAME) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(app_id))
            if !app_id.is_empty() && app_id.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            Ok(Some(app_id.clone()))
        }
        Some(_) => Err(CmdError::bad_request(format!("{GAME}: a game's id"))),
    }
}

impl SteamChange {
    pub(super) fn asked(args: &Value) -> Result<SteamChange, CmdError> {
        let set_up = match args.get(SET_UP) {
            None => false,
            Some(Value::Bool(set_up)) => *set_up,
            Some(_) => return Err(CmdError::bad_request(format!("{SET_UP}: true or false"))),
        };
        let run_with = match args.get(RUN_WITH) {
            None => None,
            Some(Value::Object(asked)) => {
                let tool = match asked.get(TOOL) {
                    None | Some(Value::Null) => None,
                    Some(Value::String(key)) => Some(key.clone()),
                    Some(_) => return Err(CmdError::bad_request(format!("{TOOL}: its key"))),
                };
                let game = game_in(&args[RUN_WITH])?;
                Some(RunWith { game, tool })
            }
            Some(_) => {
                return Err(CmdError::bad_request(format!(
                    "{RUN_WITH}: {{{GAME}, {TOOL}}}"
                )));
            }
        };
        if !set_up && run_with.is_none() {
            return Err(CmdError::bad_request(format!("{SET_UP} or {RUN_WITH}")));
        }
        Ok(SteamChange { set_up, run_with })
    }

    #[must_use]
    pub(super) fn state(&self) -> Value {
        json!({
            SET_UP: self.set_up,
            RUN_WITH: self.run_with.as_ref().map(|run_with| json!({GAME: run_with.game})),
        })
    }

    fn rewrites(&self, root: &Path) -> Result<Vec<steam_files::Rewrite>, CmdError> {
        let mut rewrites = Vec::new();
        if self.set_up {
            rewrites.extend(steam_files::games_set_up(
                root,
                &installed::launched_app_ids(root),
            )?);
        }
        if let Some(run_with) = &self.run_with {
            rewrites.extend(run_with.rewrite(root)?);
        }
        Ok(rewrites)
    }

    pub(super) async fn made(&self, root: PathBuf) -> Result<(), CmdError> {
        let proc = processes::proc_folder();
        let running = steam_processes(proc.clone()).await?;
        if running.a_game {
            return Err(CmdError::new("playing", "Close the game first".into()));
        }
        let change = self.clone();
        let steam_root = root.clone();
        let changes_nothing =
            blocking(move || Ok(change.rewrites(&steam_root)?.is_empty())).await?;
        if changes_nothing {
            return Ok(());
        }
        if running.steam {
            shut_down_steam(&proc).await?;
        }
        let change = self.clone();
        let written = blocking(move || {
            let rewrites = change.rewrites(&root)?;
            rewrites.iter().try_for_each(steam_files::Rewrite::write)
        })
        .await;
        let restarted = if running.steam {
            start_steam_again().await
        } else {
            Ok(())
        };
        written?;
        restarted
    }
}

impl RunWith {
    fn rewrite(&self, root: &Path) -> Result<Option<steam_files::Rewrite>, CmdError> {
        let tools = library::tools_in(root, &system_root());
        let tool = match &self.tool {
            None => None,
            Some(key) => Some(tools.steams_name(key).ok_or_else(|| {
                CmdError::not_found(format!("{key} isn't among Steam's Proton versions"))
            })?),
        };
        let whom = self.game.as_deref().map_or(For::EveryOtherGame, For::Game);
        steam_files::steam_play_rewrite(root, |config| config.with(whom, tool))
    }
}

async fn blocking<Done: Send + 'static>(
    work: impl FnOnce() -> Result<Done, CmdError> + Send + 'static,
) -> Result<Done, CmdError> {
    task::spawn_blocking(work)
        .await
        .map_err(|error: JoinError| CmdError::new("internal", error.to_string()))
        .flatten()
}

async fn steam_processes(proc: PathBuf) -> Result<SteamProcesses, CmdError> {
    blocking(move || Ok(processes::running(&proc))).await
}

async fn shut_down_steam(proc: &Path) -> Result<(), CmdError> {
    let mut command = Command::new(STEAM);
    command
        .arg("-shutdown")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    child_env(&mut command, None);
    let mut shutdown = tokio::process::Command::from(command);
    shutdown.kill_on_drop(true);
    let closed = time::timeout(STEAM_CLOSES_WITHIN, async {
        shutdown
            .status()
            .await
            .map_err(|error| CmdError::new("failed", format!("{STEAM} -shutdown: {error}")))?;
        while steam_processes(proc.to_path_buf()).await?.steam {
            time::sleep(STEAM_EXIT_POLL).await;
        }
        Ok(())
    })
    .await;
    closed.unwrap_or_else(|_| {
        Err(CmdError::new(
            "steam_busy",
            "Steam didn't close. Quit it yourself, then try again.".into(),
        ))
    })
}

async fn start_steam_again() -> Result<(), CmdError> {
    spawn::start_in_background(&[STEAM, "-silent"], None)
        .await
        .map_err(|error| {
            CmdError::new("failed", format!("Steam didn't start again: {}", error.msg))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_sets_games_up_or_says_what_they_run_with() {
        let asked = SteamChange::asked(
            &json!({"set_up": true, "run_with": {"game": "70", "tool": "ge_proton"}}),
        )
        .unwrap();
        assert_eq!(
            asked,
            SteamChange {
                set_up: true,
                run_with: Some(RunWith {
                    game: Some("70".into()),
                    tool: Some("ge_proton".into()),
                }),
            }
        );
        let steams_own = SteamChange::asked(&json!({"run_with": {}})).unwrap();
        assert_eq!(
            steams_own.state(),
            json!({"set_up": false, "run_with": {"game": null}})
        );
    }

    #[test]
    fn anything_else_is_refused() {
        for wrong in [
            json!({}),
            json!({"set_up": false}),
            json!({"set_up": 1}),
            json!({"run_with": "ge_proton"}),
            json!({"run_with": {"tool": 9}}),
            json!({"run_with": {"game": "../70", "tool": "proton_9"}}),
        ] {
            let refused = SteamChange::asked(&wrong).unwrap_err();
            assert_eq!(refused.code, "bad_request", "{wrong}");
        }
    }
}
