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
use super::own_devices::{self, OwnDevices};
use super::row_status::Reporter;
use super::session::{Ended, Session};
use super::triggers::Triggers;

const SOCKETS: &str = "mars-ext";
const UNIT_TEMPLATE: &str = "mars-ext";
const SLICE_PREFIX: &str = "app-mars\\x2dextensions-";
const ESCAPED_DASH: &str = "\\x2d";
const STOP_WITHIN: Duration = Duration::from_secs(10);
const STEADY: Duration = Duration::from_secs(30);
pub(super) const STOPPED_AFTER_FAILURES: usize = 4;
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
    pub socket: PathBuf,
    pub commands: mpsc::Receiver<Cmd>,
    pub reporter: Reporter,
    pub failures: usize,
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
        let mut devices = (self.manifest.wake == Wake::Devices)
            .then(|| OwnDevices::following(&self.ctx.hub, &self.manifest.id));
        let mut woken = Woken::Started;
        let mut failures = self.failures;
        loop {
            if let Some(devices) = devices.as_mut()
                && !devices.any_connected()
            {
                failures = 0;
                self.reporter.stopped(false);
                woken = self.without_a_device(woken, devices).await;
            }
            let first = match woken {
                Woken::Removed => return,
                Woken::Asked(cmd) => Some(cmd),
                Woken::Started | Woken::Triggered => None,
            };
            let began = Instant::now();
            let ended = match self.connected().await {
                Ok(stream) => {
                    let session = Session::new(
                        &self.ctx,
                        &self.hooks,
                        &self.manifest,
                        &self.reporter,
                        stream,
                    );
                    let running =
                        session.run(first, &mut self.commands, &triggers, devices.as_mut());
                    until_ended(Box::pin(running), &self.reporter).await
                }
                Err(error) => {
                    log::warn!("extension {} didn't start: {error}", self.manifest.id);
                    refuse_unstarted(first, &self.manifest);
                    Ended::NotStarted
                }
            };
            failures = match ended {
                Ended::NoDevice => 0,
                Ended::Stopped { .. } if began.elapsed() >= STEADY => 0,
                Ended::Stopped { triggered: false } if self.manifest.wake == Wake::Triggers => 0,
                _ => failures + 1,
            };
            self.report_if_stopped(failures);
            woken = match (ended, self.manifest.wake) {
                (Ended::Removed, _) => Woken::Removed,
                (Ended::NoDevice, _) => Woken::Started,
                (Ended::Stopped { triggered: true }, Wake::Triggers)
                | (Ended::Stopped { .. } | Ended::NotStarted, Wake::WhileOn | Wake::Devices) => {
                    self.paused(retry_pause(failures), devices.as_mut()).await
                }
                (Ended::Stopped { .. } | Ended::NotStarted, Wake::Triggers) => {
                    self.asleep(&triggers).await
                }
            };
        }
    }

    fn report_if_stopped(&self, failures: usize) {
        let runs_by_itself = self.manifest.wake != Wake::Triggers;
        self.reporter
            .stopped(runs_by_itself && failures >= STOPPED_AFTER_FAILURES);
    }

    async fn asleep(&mut self, triggers: &Triggers) -> Woken {
        tokio::select! {
            () = triggers.fired() => Woken::Triggered,
            cmd = self.commands.recv() => cmd.map_or(Woken::Removed, Woken::Asked),
        }
    }

    async fn paused(&mut self, pause: Duration, devices: Option<&mut OwnDevices>) -> Woken {
        tokio::select! {
            cmd = self.commands.recv() => cmd.map_or(Woken::Removed, Woken::Asked),
            () = time::sleep(pause) => Woken::Started,
            () = own_devices::none_connected(devices) => Woken::Started,
        }
    }

    async fn without_a_device(&mut self, woken: Woken, devices: &mut OwnDevices) -> Woken {
        match woken {
            Woken::Removed => return Woken::Removed,
            Woken::Asked(cmd) => refuse_without_a_device(cmd, &self.manifest),
            Woken::Started | Woken::Triggered => {}
        }
        loop {
            tokio::select! {
                () = devices.connected() => return Woken::Started,
                cmd = self.commands.recv() => match cmd {
                    Some(cmd) => refuse_without_a_device(cmd, &self.manifest),
                    None => return Woken::Removed,
                },
            }
        }
    }

    async fn connected(&self) -> anyhow::Result<UnixStream> {
        let socket = &self.socket;
        match UnixStream::connect(socket).await {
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
        Ok(UnixStream::connect(socket).await?)
    }
}

async fn until_ended(
    mut running: impl Future<Output = Ended> + Unpin,
    reporter: &Reporter,
) -> Ended {
    if let Ok(ended) = time::timeout(STEADY, &mut running).await {
        return ended;
    }
    reporter.stopped(false);
    running.await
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

fn refuse_without_a_device(cmd: Cmd, manifest: &Manifest) {
    cmd.reply.err(own_devices::none_of(manifest));
}

#[must_use]
pub(super) fn socket_path(id: &str) -> PathBuf {
    xdg::runtime().join(SOCKETS).join(format!("{id}.sock"))
}

#[must_use]
pub(super) fn socket_unit(id: &str) -> String {
    format!("{UNIT_TEMPLATE}@{}.socket", unit_instance(id))
}

#[must_use]
pub(super) fn service_unit(id: &str) -> String {
    format!("{UNIT_TEMPLATE}@{}.service", unit_instance(id))
}

#[must_use]
pub(super) fn slice(id: &str) -> String {
    format!("{SLICE_PREFIX}{}.slice", unit_instance(id))
}

#[must_use]
pub(super) fn unit_instance(id: &str) -> String {
    id.replace('-', ESCAPED_DASH)
}

pub(super) async fn stop_units(id: &str) {
    let manager = match UserManager::shared().await {
        Ok(manager) => manager,
        Err(error) => {
            log::warn!("extension {id}'s units weren't stopped: {error}");
            return;
        }
    };
    for unit in [service_unit(id), socket_unit(id)] {
        match time::timeout(STOP_WITHIN, manager.stopped(&unit)).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => log::warn!("stopping {unit}: {error}"),
            Err(_) => log::warn!("{unit} didn't stop within {STOP_WITHIN:?}"),
        }
    }
}

pub(super) async fn forget_failed_starts(id: &str) {
    let manager = match UserManager::shared().await {
        Ok(manager) => manager,
        Err(error) => {
            log::warn!("extension {id}'s failed starts weren't forgotten: {error}");
            return;
        }
    };
    for unit in [service_unit(id), socket_unit(id)] {
        if let Err(error) = manager.forget_failure(&unit).await {
            log::warn!("forgetting how {unit} failed: {error}");
        }
    }
}
