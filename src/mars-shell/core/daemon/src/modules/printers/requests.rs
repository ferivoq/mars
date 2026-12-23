use std::path::PathBuf;
use std::time::Duration;

use tokio::task;

use super::ipp::{self, Group};
use super::tools;
use crate::mailbox::CmdError;
use crate::util::atomic_file;
use crate::util::xdg;

const SCHEDULER: &str = "ipp://localhost/";
const CONNECTED_WITHIN_SECONDS: &str = "5";

#[derive(Debug, Clone, Copy)]
pub(super) enum Request {
    Printer,
    Jobs,
    Subscriptions,
    Subscribe,
}

impl Request {
    fn file(self) -> (&'static str, &'static str) {
        match self {
            Request::Printer => ("printer.test", include_str!("printer.test")),
            Request::Jobs => ("jobs.test", include_str!("jobs.test")),
            Request::Subscriptions => ("subscriptions.test", include_str!("subscriptions.test")),
            Request::Subscribe => ("subscribe.test", include_str!("subscribe.test")),
        }
    }

    async fn written(self) -> Result<PathBuf, CmdError> {
        let (name, request) = self.file();
        let path = xdg::runtime().join("mars-printers").join(name);
        let target = path.clone();
        task::spawn_blocking(move || atomic_file::written_if_changed(&target, request))
            .await
            .map_err(|error| CmdError::new("failed", format!("writing {name}: {error}")))?
            .map_err(|error| CmdError::new("failed", format!("writing {name}: {error}")))?;
        Ok(path)
    }

    async fn ask(self, uri: &str, within: Duration) -> Result<Vec<Group>, CmdError> {
        let path = self.written().await?;
        let file = path.to_string_lossy();
        let args = ["-j", "-T", CONNECTED_WITHIN_SECONDS, uri, &file];
        let report = tools::text("ipptool", &args, within).await?;
        Ok(ipp::response_groups(&report))
    }

    pub(super) async fn ask_scheduler(self) -> Result<Vec<Group>, CmdError> {
        self.ask(SCHEDULER, tools::LOCAL_WITHIN).await
    }
}

pub(super) async fn printer_attributes(uri: &str) -> Result<Group, CmdError> {
    let groups = Request::Printer.ask(uri, tools::DEVICE_WITHIN).await?;
    Ok(groups.into_iter().next().unwrap_or_default())
}
