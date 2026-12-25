use std::io;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::time;

use crate::util::child_env::child_env;

const SCRIPT: &str = "mars-game";
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

async fn output_of(arguments: &[&str]) -> io::Result<Vec<u8>> {
    let mut command = Command::new(mars_prefix::scripts().join(SCRIPT));
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    child_env(&mut command, None);
    let mut command = tokio::process::Command::from(command);
    command.kill_on_drop(true);
    let output = time::timeout(ANSWERS_WITHIN, command.output()).await??;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other(format!("{SCRIPT}: {}", output.status)))
    }
}

pub(super) async fn machine() -> Option<Value> {
    output_of(&["--machine"])
        .await
        .and_then(|told| Ok(serde_json::from_slice(&told)?))
        .inspect_err(|error| log::warn!("gamemode: what the graphics here can do: {error}"))
        .ok()
}

pub(super) async fn refresh(app_id: &str) {
    if let Err(error) = output_of(&["--refresh", app_id]).await {
        log::warn!("gamemode: giving the running game its settings: {error}");
    }
}
