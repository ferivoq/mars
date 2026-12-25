use std::fs;
use std::path::Path;

use serde_json::Value;
use serde_json::json;
use tokio::task;
use tokio::task::JoinError;

use super::library;
use super::process_end::ProcessEnd;
use super::processes;
use super::processes::Launch;
use super::started_with::StartedWith;
use crate::util::steam::installed;

const BOOT_TIME: &str = "btime ";

pub(super) struct OpenGame {
    pub launch: Launch,
    pub started_with: Option<StartedWith>,
    pub window: Option<String>,
    name: String,
    since: Option<u64>,
    end: ProcessEnd,
}

struct Known {
    name: Option<String>,
    since: Option<u64>,
    started_with: Option<StartedWith>,
}

impl Known {
    fn about(launch: &Launch) -> Option<Known> {
        let proc = processes::proc_folder();
        if processes::launch_by(&proc, launch.pid).as_ref() != Some(launch) {
            return None;
        }
        Some(Known {
            name: installed::manifest_of(&installed::root(), &launch.app_id)
                .map(|app| library::plain_name(&app.name)),
            since: started_at(&proc, launch.pid),
            started_with: StartedWith::recorded(&proc, &launch.app_id),
        })
    }
}

fn started_at(proc: &Path, pid: u32) -> Option<u64> {
    let ticks = processes::stat_of(proc, pid)?.started;
    let stat = fs::read_to_string(proc.join("stat")).ok()?;
    let boot: u64 = stat
        .lines()
        .find_map(|line| line.strip_prefix(BOOT_TIME))?
        .trim()
        .parse()
        .ok()?;
    Some(boot + ticks / rustix::param::clock_ticks_per_second())
}

impl OpenGame {
    pub(super) async fn of(
        launch: Launch,
        window_title: Option<&str>,
    ) -> Result<Option<OpenGame>, JoinError> {
        let Ok(end) = ProcessEnd::of(launch.pid) else {
            return Ok(None);
        };
        let about = launch.clone();
        let Some(known) = task::spawn_blocking(move || Known::about(&about)).await? else {
            return Ok(None);
        };
        let Some(name) = known.name.or_else(|| window_title.map(String::from)) else {
            return Ok(None);
        };
        Ok(Some(OpenGame {
            launch,
            started_with: known.started_with,
            window: None,
            name,
            since: known.since,
            end,
        }))
    }

    pub(super) async fn shown_in(&mut self, window: Option<String>) -> Result<(), JoinError> {
        self.window = window;
        if self.started_with.is_some() {
            return Ok(());
        }
        let app_id = self.launch.app_id.clone();
        self.started_with =
            task::spawn_blocking(move || StartedWith::recorded(&processes::proc_folder(), &app_id))
                .await?;
        Ok(())
    }

    pub(super) async fn ended(&self) {
        self.end.reached().await;
    }

    #[must_use]
    pub(super) fn is_live(&self) -> bool {
        self.started_with.is_some_and(|started| started.live)
    }

    #[must_use]
    pub(super) fn state(&self) -> Value {
        json!({
            "id": self.launch.app_id,
            "name": self.name,
            "since": self.since,
            "pid": self.launch.pid,
        })
    }
}
