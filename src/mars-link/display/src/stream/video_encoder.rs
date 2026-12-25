use std::io;
use std::path::Path;
use std::path::PathBuf;

use mars_core_proto::Role;
use mars_core_proto::client::CallError;
use mars_core_proto::client::Client;
use mars_core_proto::paths;
use mars_core_proto::video_encoder::FAMILY_ARG;
use mars_core_proto::video_encoder::FORGET;
use mars_core_proto::video_encoder::Family;
use mars_core_proto::video_encoder::PICK;
pub use mars_core_proto::video_encoder::VideoEncoder;
use serde_json::Value;
use serde_json::json;

use super::StreamError;

const FAMILY: Family = Family::Gstreamer;

pub(super) fn picked() -> Result<VideoEncoder, StreamError> {
    picked_at(&core_socket())
}

pub(super) fn forget() {
    forget_at(&core_socket());
}

fn core_socket() -> PathBuf {
    paths::live_dir().join(paths::SOCKET)
}

fn picked_at(socket: &Path) -> Result<VideoEncoder, StreamError> {
    serde_json::from_value(answer_at(socket, PICK)?).map_err(|error| {
        StreamError::NoVideoEncoder(format!(
            "the Mars shell picked a video encoder this version can't use: {error}"
        ))
    })
}

fn forget_at(socket: &Path) {
    if let Err(error) = answer_at(socket, FORGET) {
        log::warn!("the Mars shell keeps the video encoder that failed: {error}");
    }
}

fn answer_at(socket: &Path, verb: &str) -> Result<Value, StreamError> {
    let mut core = Client::connect(socket, Role::Ctl).map_err(|error| no_shell(&error))?;
    core.call(verb, json!({ FAMILY_ARG: FAMILY }))
        .map_err(|error| no_shell(&error))?
        .map_err(|refused| StreamError::NoVideoEncoder(words(refused)))
}

fn no_shell(error: &io::Error) -> StreamError {
    log::warn!("asking the Mars shell about the video encoder: {error}");
    StreamError::NoShell
}

fn words(refused: CallError) -> String {
    if refused.msg.is_empty() {
        refused.code
    } else {
        refused.msg
    }
}

#[cfg(test)]
mod tests;
