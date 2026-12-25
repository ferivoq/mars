use std::process::Output;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::time;

use crate::mailbox::CmdError;

const FAILED: &str = "failed";
const SAID_AT_MOST: usize = 200;

pub(super) const LOCAL_WITHIN: Duration = Duration::from_secs(10);
pub(super) const DEVICE_WITHIN: Duration = Duration::from_secs(6);

pub(super) async fn output(
    program: &str,
    args: &[&str],
    within: Duration,
) -> Result<Output, CmdError> {
    time::timeout(within, output_whenever(program, args))
        .await
        .unwrap_or_else(|_| Err(CmdError::new(FAILED, format!("{program} didn't answer"))))
}

pub(super) async fn output_whenever(program: &str, args: &[&str]) -> Result<Output, CmdError> {
    Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| CmdError::new(FAILED, format!("{program} didn't start: {error}")))
}

pub(super) async fn text(
    program: &str,
    args: &[&str],
    within: Duration,
) -> Result<String, CmdError> {
    let out = output(program, args, within).await?;
    if !out.status.success() {
        return Err(CmdError::new(FAILED, last_line_said(program, &out)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub(super) fn last_line_said(program: &str, out: &Output) -> String {
    let said = String::from_utf8_lossy(&out.stderr);
    match said.lines().map(str::trim).rfind(|line| !line.is_empty()) {
        Some(line) => line.chars().take(SAID_AT_MOST).collect(),
        None => format!("{program} failed"),
    }
}
