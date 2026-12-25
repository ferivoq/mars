use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const PICK: &str = "video_encoder.pick";
pub const FORGET: &str = "video_encoder.forget";
pub const FAMILY_ARG: &str = "family";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Ffmpeg,
    Gstreamer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum VideoEncoder {
    Va {
        encoder: String,
        node: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        postproc: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        low_power: bool,
    },
    Nvenc {
        encoder: String,
    },
    Software {
        encoder: String,
    },
}
