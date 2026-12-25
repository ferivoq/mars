use std::process::Stdio;

use serde_json::{Value, json};

use super::places::Places;
use super::trial_file::{OffReason, TrialStage, TrialState};
use super::trial_with_stage;
use crate::mailbox::CmdError;

const KEEP_UNIT: &str = "mars-drivers-keep.service";
const AGAIN_UNIT: &str = "mars-drivers-again.service";
const NOT_KEPT: &str = "The driver couldn't be kept";
const NOT_BACK_ON: &str = "NVIDIA's driver couldn't be turned back on. It may not be ready for \
                           every Linux installed here.";

pub(super) async fn keep(places: Places) -> Result<Value, CmdError> {
    let (_, stage) = read(places).await?;
    can_be_kept(stage)?;
    let kept = start(KEEP_UNIT, &["--no-ask-password"]).await;
    kept.map_err(|error| failed("keeping the driver", &error, NOT_KEPT))
}

pub(super) async fn try_again(places: Places) -> Result<Value, CmdError> {
    let reading = places.clone();
    let (state, _) = read(reading).await?;
    can_be_tried_again(&state)?;
    start(AGAIN_UNIT, &[])
        .await
        .map_err(|error| failed("trying the driver again", &error, NOT_BACK_ON))?;
    let (state, _) = read(places).await?;
    if state.off.is_some() {
        return Err(CmdError::new("failed", NOT_BACK_ON.to_string()));
    }
    Ok(json!({}))
}

pub(super) fn can_be_kept(stage: Option<TrialStage>) -> Result<(), CmdError> {
    let refused = |why: &str| Err(CmdError::new("refused", why.to_string()));
    match stage {
        None => Err(CmdError::not_found("no driver is being tried".to_string())),
        Some(TrialStage::ToRestart) => refused("restart to try the driver first"),
        Some(TrialStage::NotRunning) => refused("the driver being tried didn't start"),
        Some(TrialStage::Running) => Ok(()),
    }
}

pub(super) fn can_be_tried_again(state: &TrialState) -> Result<(), CmdError> {
    match state.off.as_ref().map(|off| off.why) {
        None => Err(CmdError::not_found("no driver is turned off".to_string())),
        Some(OffReason::NoModule) => Err(CmdError::new(
            "refused",
            "the driver isn't ready for this Linux yet".to_string(),
        )),
        Some(OffReason::Unkept | OffReason::SessionFailed | OffReason::ByHand) => Ok(()),
    }
}

async fn read(places: Places) -> Result<(TrialState, Option<TrialStage>), CmdError> {
    tokio::task::spawn_blocking(move || trial_with_stage(&places))
        .await
        .map_err(|error| CmdError::new("failed", error.to_string()))
}

async fn start(unit: &str, options: &[&str]) -> Result<Value, String> {
    let out = tokio::process::Command::new("systemctl")
        .arg("start")
        .args(options)
        .arg(unit)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        return Ok(json!({}));
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
}

fn failed(doing: &str, error: &str, words: &str) -> CmdError {
    log::warn!("drivers: {doing}: {error}");
    CmdError::new("failed", words.to_string())
}
