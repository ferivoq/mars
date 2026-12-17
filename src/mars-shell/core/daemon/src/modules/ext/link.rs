use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::time;
use tokio::time::Instant;

use crate::hooks::Hooks;
use crate::mailbox::{Cmd, CmdError};
use crate::module::Ctx;
use crate::util::user_manager::UserManager;
use crate::util::xdg;

use super::manifest::{Manifest, Wake};
use super::session::{Ended, Session};
use super::triggers::Triggers;

const SOCKETS: &str = "mars-ext";
const STEADY: Duration = Duration::from_secs(30);
const RETRY_AFTER: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_mins(2),
    Duration::from_mins(5),
];

pub(super) struct Link {
    pub ctx: Ctx,
    pub hooks: Hooks,
    pub manifest: Arc<Manifest>,
    pub commands: mpsc::Receiver<Cmd>,
}

enum Woken {
    Started,
    Triggered,
    Asked(Cmd),
    Removed,
}

impl Link {
    pub(super) async fn run(mut self) {
        let triggers = Triggers::watching(&self.manifest);
        let mut woken = Woken::Started;
        let mut failures = 0;
        loop {
            let first = match woken {
                Woken::Removed => return,
                Woken::Asked(cmd) => Some(cmd),
                Woken::Started | Woken::Triggered => None,
            };
            let began = Instant::now();
            let ended = match self.connected().await {
                Ok(stream) => {
                    Session::new(&self.ctx, &self.hooks, &self.manifest, stream)
                        .run(first, &mut self.commands, &triggers)
                        .await
                }
                Err(error) => {
                    log::warn!("extension {} didn't start: {error}", self.manifest.id);
                    refuse_unstarted(first, &self.manifest);
                    Ended::NotStarted
                }
            };
            failures = match ended {
                Ended::Stopped { .. } if began.elapsed() >= STEADY => 0,
                Ended::Stopped { triggered: false } if self.manifest.wake == Wake::Triggers => 0,
                _ => failures + 1,
            };
            woken = match (ended, self.manifest.wake) {
                (Ended::Removed, _) => Woken::Removed,
                (Ended::Stopped { triggered: true }, Wake::Triggers)
                | (Ended::Stopped { .. } | Ended::NotStarted, Wake::WhileOn) => {
                    self.paused(retry_pause(failures)).await
                }
                (Ended::Stopped { .. } | Ended::NotStarted, Wake::Triggers) => {
                    self.asleep(&triggers).await
                }
            };
        }
    }

    async fn asleep(&mut self, triggers: &Triggers) -> Woken {
        tokio::select! {
            () = triggers.fired() => Woken::Triggered,
            cmd = self.commands.recv() => cmd.map_or(Woken::Removed, Woken::Asked),
        }
    }

    async fn paused(&mut self, pause: Duration) -> Woken {
        tokio::select! {
            cmd = self.commands.recv() => cmd.map_or(Woken::Removed, Woken::Asked),
            () = time::sleep(pause) => Woken::Started,
        }
    }

    async fn connected(&self) -> anyhow::Result<UnixStream> {
        let socket = socket_path(&self.manifest.id);
        match UnixStream::connect(&socket).await {
            Ok(stream) => return Ok(stream),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) => {}
            Err(error) => return Err(error.into()),
        }
        let unit = socket_unit(&self.manifest.id);
        UserManager::shared().await?.ran(&unit).await?;
        Ok(UnixStream::connect(&socket).await?)
    }
}

pub(super) fn retry_pause(failures: usize) -> Duration {
    match failures {
        0 => Duration::ZERO,
        _ => RETRY_AFTER[(failures - 1).min(RETRY_AFTER.len() - 1)],
    }
}

fn refuse_unstarted(first: Option<Cmd>, manifest: &Manifest) {
    if let Some(cmd) = first {
        cmd.reply.err(CmdError::unavailable(format!(
            "{} didn't start",
            manifest.name
        )));
    }
}

#[must_use]
fn socket_path(id: &str) -> PathBuf {
    xdg::runtime().join(SOCKETS).join(format!("{id}.sock"))
}

#[must_use]
fn socket_unit(id: &str) -> String {
    format!("mars-ext@{id}.socket")
}
