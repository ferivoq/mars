use std::path::PathBuf;

use serde_json::Value;
use tokio::task::JoinError;
use tokio::task::JoinSet;

use super::playing::Edit;
use super::processes::Launch;
use super::restart;
use super::steam_change::SteamChange;
use crate::mailbox::CmdError;
use crate::mailbox::Reply;

pub(super) struct Finished {
    pub reply: Reply,
    pub answer: Result<(), CmdError>,
    pub then: Option<Edit>,
}

enum Doing {
    ChangingSteam(SteamChange),
    Restarting(Value),
}

#[derive(Default)]
pub(super) struct Jobs {
    running: JoinSet<Finished>,
    doing: Option<Doing>,
}

impl Jobs {
    pub(super) fn idle(&self) -> Result<(), CmdError> {
        if self.doing.is_none() {
            return Ok(());
        }
        Err(CmdError::new("busy", "Steam is being changed".into()))
    }

    pub(super) fn change_steam(
        &mut self,
        root: PathBuf,
        change: SteamChange,
        then: Option<Edit>,
        reply: Reply,
    ) {
        self.doing = Some(Doing::ChangingSteam(change.clone()));
        self.running.spawn(async move {
            Finished {
                answer: change.made(root).await,
                then,
                reply,
            }
        });
    }

    pub(super) fn restart(&mut self, launch: Launch, game: Value, reply: Reply) {
        self.doing = Some(Doing::Restarting(game));
        self.running.spawn(async move {
            Finished {
                answer: restart::restarted(launch).await,
                then: None,
                reply,
            }
        });
    }

    pub(super) async fn ended(&mut self) -> Option<Result<Finished, JoinError>> {
        let ended = self.running.join_next().await?;
        self.doing = None;
        Some(ended)
    }

    #[must_use]
    pub(super) fn changing(&self) -> Option<Value> {
        match &self.doing {
            Some(Doing::ChangingSteam(change)) => Some(change.state()),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn restarting(&self) -> Option<&Value> {
        match &self.doing {
            Some(Doing::Restarting(game)) => Some(game),
            _ => None,
        }
    }
}
