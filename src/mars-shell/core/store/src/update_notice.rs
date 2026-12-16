use std::cmp::Ordering;
use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

use mars_core_proto::Role;
use mars_core_proto::client::CallError;
use mars_core_proto::client::Client;
use mars_core_proto::paths;
use mars_pacman::Relation;
use mars_pacman::vercmp;
use serde_json::Value;
use serde_json::json;
use thiserror::Error;

use crate::check_exit::CheckExit;
use crate::live;
use crate::pacman::PackageDbs;
use crate::pacman::PackageDbsError;
use crate::pacman::last_full_upgrade;
use crate::plan::PrivateSync;
use crate::plan::SyncError;
use crate::plan::user_folder;

const AT_MOST_EVERY: Duration = Duration::from_hours(7 * 24);
const POSTED_FILE: &str = "mars/store/update-notice";
const WAITING: &str = "store.update_waiting";
const DONE: &str = "store.update_done";
const RELEASE_PACKAGE: &str = "mars-system";
const URGENT_RELEASE: &str = "mars-urgent";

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
    #[error(transparent)]
    Packages(#[from] PackageDbsError),
    #[error("no core to tell: {0}")]
    NoCore(io::Error),
    #[error("core refused it: {0}")]
    Refused(CallError),
    #[error("remembering it in {}: {source}", path.display())]
    Remember { path: PathBuf, source: io::Error },
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Waiting {
    Nothing,
    Update,
    Urgent { release: String },
}

trait Machine {
    fn now(&self) -> SystemTime;
    fn last_upgrade(&self) -> Option<SystemTime>;
    fn pacman_is_running(&self) -> bool;
    fn waiting(&self) -> Result<Waiting, UpdateNoticeError>;
    fn post(&self, urgent: bool) -> Result<(), UpdateNoticeError>;
    fn withdraw(&self) -> Result<(), UpdateNoticeError>;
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
            | UpdateNoticeError::Packages(_)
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

    fn waiting(&self) -> Result<Waiting, UpdateNoticeError> {
        PrivateSync::in_cache().refreshed()?;
        Ok(waiting_in(&live::read_now()?.packages))
    }

    fn post(&self, urgent: bool) -> Result<(), UpdateNoticeError> {
        told_to_core(WAITING, json!({ "urgent": urgent }))
    }

    fn withdraw(&self) -> Result<(), UpdateNoticeError> {
        told_to_core(DONE, json!({}))
    }
}

fn told_to_core(verb: &str, args: Value) -> Result<(), UpdateNoticeError> {
    let socket = paths::live_dir().join(paths::SOCKET);
    let mut core = Client::connect(&socket, Role::Ctl).map_err(UpdateNoticeError::NoCore)?;
    core.call(verb, args)
        .map_err(UpdateNoticeError::NoCore)?
        .map_err(UpdateNoticeError::Refused)?;
    Ok(())
}

fn waiting_in(packages: &PackageDbs) -> Waiting {
    let updates = packages.updates();
    if updates.is_empty() {
        return Waiting::Nothing;
    }
    let urgent = updates
        .iter()
        .find(|update| update.installed.name == RELEASE_PACKAGE)
        .and_then(|update| {
            let release = urgent_release(packages)?;
            (vercmp(update.installed.version, release) == Ordering::Less).then_some(release)
        });
    urgent.map_or(Waiting::Update, |release| Waiting::Urgent {
        release: release.to_string(),
    })
}

fn urgent_release(packages: &PackageDbs) -> Option<&str> {
    packages
        .available(RELEASE_PACKAGE)?
        .provides
        .lines()
        .map(Relation::of)
        .find(|provided| provided.name == URGENT_RELEASE)
        .map(|provided| provided.version)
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
    let urgent_release = match machine.waiting()? {
        Waiting::Nothing => return Ok(UpdateNotice::NothingWaiting),
        Waiting::Update => None,
        Waiting::Urgent { release } => Some(release),
    };
    let is_news = urgent_release.is_some() && urgent_release != urgent_release_posted(posted_file);
    if !(is_news || a_week_passed(machine, posted_file)) || machine.pacman_is_running() {
        return Ok(UpdateNotice::NotDue);
    }
    machine.post(urgent_release.is_some())?;
    remembered(posted_file, machine.now(), urgent_release.as_deref())
        .map_err(remember_failed(posted_file))?;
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
    machine.withdraw()?;
    fs::remove_file(posted_file).map_err(remember_failed(posted_file))
}

fn a_week_passed(machine: &impl Machine, posted_file: &Path) -> bool {
    let now = machine.now();
    let a_week_ago_or_more = |last: SystemTime| {
        now.duration_since(last)
            .map_or(true, |age| age >= AT_MOST_EVERY)
    };
    posted_at(posted_file).is_none_or(a_week_ago_or_more)
        && machine.last_upgrade().is_none_or(a_week_ago_or_more)
}

fn posted_at(posted_file: &Path) -> Option<SystemTime> {
    fs::metadata(posted_file)
        .and_then(|file| file.modified())
        .ok()
}

fn urgent_release_posted(posted_file: &Path) -> Option<String> {
    fs::read_to_string(posted_file).ok()
}

fn remembered(posted_file: &Path, now: SystemTime, urgent_release: Option<&str>) -> io::Result<()> {
    if let Some(folder) = posted_file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = fs::File::create(posted_file)?;
    file.write_all(urgent_release.unwrap_or_default().as_bytes())?;
    file.set_modified(now)
}

fn remember_failed(posted_file: &Path) -> impl Fn(io::Error) -> UpdateNoticeError {
    move |source| UpdateNoticeError::Remember {
        path: posted_file.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests;
