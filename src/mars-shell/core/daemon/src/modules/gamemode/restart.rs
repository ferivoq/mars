use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use rustix::process::Pid;
use rustix::process::Signal;
use tokio::task;
use tokio::time;

use super::process_end::ProcessEnd;
use super::processes;
use super::processes::Launch;
use crate::mailbox::CmdError;
use crate::modules::spawn;
use crate::util::steam::game::RUN_URL;

pub(super) const TIMEOUT: Duration = Duration::from_mins(1);
const CLOSES_WITHIN: Duration = Duration::from_secs(8);
const KILLED_WITHIN: Duration = Duration::from_secs(5);
const STEAM_NOTICES_WITHIN: Duration = Duration::from_secs(1);
const STARTS_WITHIN: Duration = Duration::from_secs(30);
const START_POLL: Duration = Duration::from_millis(500);
const STEAM: &str = "steam";

pub(super) async fn restarted(launch: Launch) -> Result<(), CmdError> {
    let proc = processes::proc_folder();
    if let Ok(end) = ProcessEnd::of(launch.pid) {
        close(&proc, launch.pid, &end).await?;
        time::sleep(STEAM_NOTICES_WITHIN).await;
    }
    let url = format!("{RUN_URL}{}", launch.app_id);
    spawn::start_in_background(&[STEAM, &url], None).await?;
    let started = time::timeout(STARTS_WITHIN, started_again(proc, launch)).await;
    started.unwrap_or(Ok(()))
}

async fn close(proc: &Path, pid: u32, end: &ProcessEnd) -> Result<(), CmdError> {
    for (signal, within) in [(Signal::TERM, CLOSES_WITHIN), (Signal::KILL, KILLED_WITHIN)] {
        let folder = proc.to_path_buf();
        blocking(move || signal_everything_below(&folder, pid, signal)).await?;
        if time::timeout(within, end.reached()).await.is_ok() {
            return Ok(());
        }
    }
    Err(CmdError::new("failed", "The game didn't close".into()))
}

fn signal_everything_below(proc: &Path, launch: u32, signal: Signal) {
    for pid in processes::descendants(proc, launch) {
        let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
            continue;
        };
        if let Err(error) = rustix::process::kill_process(pid, signal) {
            log::info!("gamemode: closing the game's process {pid:?}: {error}");
        }
    }
}

async fn started_again(proc: PathBuf, before: Launch) -> Result<(), CmdError> {
    loop {
        time::sleep(START_POLL).await;
        let folder = proc.clone();
        let running = blocking(move || processes::launches(&folder)).await?;
        if running
            .iter()
            .any(|launch| launch.app_id == before.app_id && launch.pid != before.pid)
        {
            return Ok(());
        }
    }
}

async fn blocking<Read: Send + 'static>(
    read: impl FnOnce() -> Read + Send + 'static,
) -> Result<Read, CmdError> {
    task::spawn_blocking(read)
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))
}
