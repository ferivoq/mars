use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

use mars_core_proto::Role;
use mars_core_proto::client::CallError;
use mars_core_proto::client::Client;
use mars_core_proto::paths;
use serde_json::json;
use thiserror::Error;

use crate::check_exit::CheckExit;
use crate::live;
use crate::pacman::last_full_upgrade;
use crate::plan;
use crate::plan::PrintError;
use crate::plan::PrivateSync;
use crate::plan::SyncError;
use crate::plan::user_folder;

const AT_MOST_EVERY: Duration = Duration::from_hours(7 * 24);
const POSTED_FILE: &str = "mars/store/update-notice";
const WAITING: &str = "store.update_waiting";
const DONE: &str = "store.update_done";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UpdateNotice {
    NotDue,
    NothingWaiting,
    Posted,
}

#[derive(Debug, Error)]
pub(crate) enum UpdateNoticeError {
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error("asking pacman what it would update: {0}")]
    Print(#[from] PrintError),
    #[error("no core to tell: {0}")]
    NoCore(io::Error),
    #[error("core refused it: {0}")]
    Refused(CallError),
    #[error("remembering it in {}: {source}", path.display())]
    Remember { path: PathBuf, source: io::Error },
}

trait Machine {
    fn now(&self) -> SystemTime;
    fn last_upgrade(&self) -> Option<SystemTime>;
    fn pacman_is_running(&self) -> bool;
    fn update_waits(&self) -> Result<bool, UpdateNoticeError>;
    fn tell_core(&self, verb: &str) -> Result<(), UpdateNoticeError>;
}

struct ThisMachine;

impl UpdateNoticeError {
    #[must_use]
    pub(crate) fn exit(&self) -> CheckExit {
        match self {
            UpdateNoticeError::Sync(SyncError::Offline) | UpdateNoticeError::NoCore(_) => {
                CheckExit::Success
            }
            UpdateNoticeError::Sync(_)
            | UpdateNoticeError::Print(_)
            | UpdateNoticeError::Refused(_)
            | UpdateNoticeError::Remember { .. } => CheckExit::Failure,
        }
    }
}

impl Machine for ThisMachine {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn last_upgrade(&self) -> Option<SystemTime> {
        last_full_upgrade().map(SystemTime::from)
    }

    fn pacman_is_running(&self) -> bool {
        let running = live::pacman_is_running();
        if running {
            log::info!("pacman is running, or was cut off and left its lock");
        }
        running
    }

    fn update_waits(&self) -> Result<bool, UpdateNoticeError> {
        let mut sync = PrivateSync::in_cache();
        sync.refreshed()?;
        Ok(plan::has_updates(sync.db_path())?)
    }

    fn tell_core(&self, verb: &str) -> Result<(), UpdateNoticeError> {
        let socket = paths::live_dir().join(paths::SOCKET);
        let mut core = Client::connect(&socket, Role::Ctl).map_err(UpdateNoticeError::NoCore)?;
        core.call(verb, json!({}))
            .map_err(UpdateNoticeError::NoCore)?
            .map_err(UpdateNoticeError::Refused)?;
        Ok(())
    }
}

pub(crate) fn checked() -> Result<UpdateNotice, UpdateNoticeError> {
    let posted_file = user_folder("XDG_STATE_HOME", ".local/state").join(POSTED_FILE);
    checked_on(&ThisMachine, &posted_file)
}

fn checked_on(
    machine: &impl Machine,
    posted_file: &Path,
) -> Result<UpdateNotice, UpdateNoticeError> {
    withdrawn_once_updated(machine, posted_file)?;
    if !is_due(machine, posted_file) {
        return Ok(UpdateNotice::NotDue);
    }
    if !machine.update_waits()? {
        return Ok(UpdateNotice::NothingWaiting);
    }
    if !is_due(machine, posted_file) {
        return Ok(UpdateNotice::NotDue);
    }
    machine.tell_core(WAITING)?;
    remembered(posted_file, machine.now()).map_err(remember_failed(posted_file))?;
    Ok(UpdateNotice::Posted)
}

fn withdrawn_once_updated(
    machine: &impl Machine,
    posted_file: &Path,
) -> Result<(), UpdateNoticeError> {
    let (Some(posted), Some(upgraded)) = (posted_at(posted_file), machine.last_upgrade()) else {
        return Ok(());
    };
    if upgraded <= posted {
        return Ok(());
    }
    machine.tell_core(DONE)?;
    fs::remove_file(posted_file).map_err(remember_failed(posted_file))
}

fn is_due(machine: &impl Machine, posted_file: &Path) -> bool {
    let now = machine.now();
    let a_week_ago_or_more = |last: SystemTime| {
        now.duration_since(last)
            .map_or(true, |age| age >= AT_MOST_EVERY)
    };
    posted_at(posted_file).is_none_or(a_week_ago_or_more)
        && machine.last_upgrade().is_none_or(a_week_ago_or_more)
        && !machine.pacman_is_running()
}

fn posted_at(posted_file: &Path) -> Option<SystemTime> {
    fs::metadata(posted_file)
        .and_then(|file| file.modified())
        .ok()
}

fn remembered(posted_file: &Path, now: SystemTime) -> io::Result<()> {
    if let Some(folder) = posted_file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::File::create(posted_file)?.set_modified(now)
}

fn remember_failed(posted_file: &Path) -> impl Fn(io::Error) -> UpdateNoticeError {
    move |source| UpdateNoticeError::Remember {
        path: posted_file.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests;
