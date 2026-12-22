use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use mars_core_proto::video_encoder::{Family, VideoEncoder};
use tokio::task;

use super::candidates;
use super::child;
use super::registry;
use super::stamp::RenderNode;
use super::va_elements;

const TRIAL_LIMIT: Duration = Duration::from_secs(5);
const TRIAL_WIDTH: u32 = 1280;
const TRIAL_HEIGHT: u32 = 720;
const TRIAL_FRAMES: u32 = 2;
const FFMPEG: &str = "ffmpeg";
const FFMPEG_UPLOAD_TO_VA: &[&str] = &["-vf", "format=nv12,hwupload"];
const FFMPEG_LOW_POWER: &[&str] = &["-low_power", "1"];
const FFMPEG_SOFTWARE_OPTIONS: &[&str] = &["-preset", "ultrafast", "-pix_fmt", "yuv420p"];
const GST_LAUNCH: &str = "gst-launch-1.0";
const GST_LINK: &str = "!";
const GST_VA_FRAMES: &str = "video/x-raw(memory:VAMemory),format=NV12";
const GST_NVENC_FORMAT: &str = "NV12";
const GST_SOFTWARE_FORMAT: &str = "I420";

pub(super) async fn first_working(
    family: Family,
    system_root: PathBuf,
    render_nodes: Vec<RenderNode>,
) -> Option<VideoEncoder> {
    for candidate in candidates_in_order(family, system_root, render_nodes).await {
        if works(family, &candidate).await {
            return Some(candidate);
        }
    }
    None
}

async fn candidates_in_order(
    family: Family,
    system_root: PathBuf,
    render_nodes: Vec<RenderNode>,
) -> Vec<VideoEncoder> {
    let (va_nodes, nvenc) = task::spawn_blocking(move || {
        (
            candidates::va_nodes(&system_root, &render_nodes),
            candidates::nvenc(family, &system_root),
        )
    })
    .await
    .expect("reading sysfs never panics");
    let mut in_order = match family {
        Family::Ffmpeg => candidates::ffmpeg_va(&va_nodes),
        Family::Gstreamer => {
            candidates::gstreamer_va(&va_nodes, &va_elements::h264_encoders().await)
        }
    };
    in_order.extend(nvenc);
    in_order.push(candidates::software(family));
    in_order
}

async fn works(family: Family, candidate: &VideoEncoder) -> bool {
    if let (Family::Gstreamer, VideoEncoder::Nvenc { encoder }) = (family, candidate)
        && !registry::lists_element(encoder).await
    {
        return false;
    }
    let (program, arguments) = match family {
        Family::Ffmpeg => (FFMPEG, ffmpeg_arguments(candidate)),
        Family::Gstreamer => (GST_LAUNCH, gstreamer_arguments(candidate)),
    };
    match child::output(program, arguments, TRIAL_LIMIT).await {
        Ok(output) if output.status.success() && !output.stdout.is_empty() => true,
        Ok(output) => {
            log::info!(
                "video encoder: {candidate:?} gave {} bytes, {}: {}",
                output.stdout.len(),
                output.status,
                last_line(&output.stderr)
            );
            false
        }
        Err(error) => {
            log::info!("video encoder: {candidate:?} through {program}: {error}");
            false
        }
    }
}

fn last_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default()
        .to_string()
}

fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

fn ffmpeg_arguments(candidate: &VideoEncoder) -> Vec<OsString> {
    let mut arguments = words(&["-loglevel", "error"]);
    if let VideoEncoder::Va { node, .. } = candidate {
        arguments.push("-vaapi_device".into());
        arguments.push(node.into());
    }
    arguments.extend(words(&["-f", "lavfi", "-i"]));
    arguments.push(format!("nullsrc=s={TRIAL_WIDTH}x{TRIAL_HEIGHT}").into());
    if matches!(candidate, VideoEncoder::Va { .. }) {
        arguments.extend(words(FFMPEG_UPLOAD_TO_VA));
    }
    arguments.push("-frames:v".into());
    arguments.push(TRIAL_FRAMES.to_string().into());
    arguments.push("-c:v".into());
    match candidate {
        VideoEncoder::Va {
            encoder, low_power, ..
        } => {
            arguments.push(encoder.into());
            if *low_power {
                arguments.extend(words(FFMPEG_LOW_POWER));
            }
        }
        VideoEncoder::Nvenc { encoder } => arguments.push(encoder.into()),
        VideoEncoder::Software { encoder } => {
            arguments.push(encoder.into());
            arguments.extend(words(FFMPEG_SOFTWARE_OPTIONS));
        }
    }
    arguments.extend(words(&["-f", "h264", "-"]));
    arguments
}

fn gstreamer_arguments(candidate: &VideoEncoder) -> Vec<OsString> {
    let size = format!("width={TRIAL_WIDTH},height={TRIAL_HEIGHT}");
    let mut arguments = words(&["-q", "videotestsrc"]);
    arguments.push(format!("num-buffers={TRIAL_FRAMES}").into());
    match candidate {
        VideoEncoder::Va {
            encoder, postproc, ..
        } => {
            linked(&mut arguments, &format!("video/x-raw,{size}"));
            if let Some(postproc) = postproc {
                linked(&mut arguments, postproc);
            }
            linked(&mut arguments, GST_VA_FRAMES);
            linked(&mut arguments, encoder);
        }
        VideoEncoder::Nvenc { encoder } => {
            linked(
                &mut arguments,
                &format!("video/x-raw,format={GST_NVENC_FORMAT},{size}"),
            );
            linked(&mut arguments, encoder);
        }
        VideoEncoder::Software { encoder } => {
            linked(
                &mut arguments,
                &format!("video/x-raw,format={GST_SOFTWARE_FORMAT},{size}"),
            );
            linked(&mut arguments, encoder);
        }
    }
    linked(&mut arguments, "fdsink");
    arguments.push("fd=1".into());
    arguments
}

fn linked(arguments: &mut Vec<OsString>, stage: &str) {
    arguments.push(GST_LINK.into());
    arguments.push(stage.into());
}
