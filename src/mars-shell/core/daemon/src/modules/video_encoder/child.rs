use std::ffi::OsString;
use std::io;
use std::process::{Output, Stdio};
use std::time::Duration;

use thiserror::Error;
use tokio::process::Command;
use tokio::time;

#[derive(Debug, Error)]
pub(super) enum ChildError {
    #[error("{0}")]
    Program(io::Error),
    #[error("still running after {} s", limit.as_secs())]
    Overran { limit: Duration },
}

pub(super) async fn output(
    program: &str,
    arguments: Vec<OsString>,
    limit: Duration,
) -> Result<Output, ChildError> {
    let mut command = std::process::Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    mars_fetch::stop_with_core(&mut command);
    let mut command = Command::from(command);
    command.kill_on_drop(true);
    let child = command.spawn().map_err(ChildError::Program)?;
    let Ok(ended) = time::timeout(limit, child.wait_with_output()).await else {
        return Err(ChildError::Overran { limit });
    };
    ended.map_err(ChildError::Program)
}
