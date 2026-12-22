use std::path::{Path, PathBuf};

use mars_core_proto::video_encoder::{Family, VideoEncoder};

use super::stamp::RenderNode;
use super::va_elements::VaEncoder;
use crate::util::pci;
use crate::util::sysfs;

const DEVICE_NODES: &str = "/dev/dri";
const DRIVERS_WITHOUT_VA_ENCODING: [&str; 2] = ["nvidia", "nouveau"];
const NVIDIA_DRIVER: &str = "nvidia";
const BOOT_DISPLAY_FLAG: &str = "boot_vga";
const IS_BOOT_DISPLAY: &str = "1";
const DISPLAY_BASE_CLASS: u32 = 0x03;
const BASE_CLASS_SHIFT: u32 = 16;
const FFMPEG_VA: &str = "h264_vaapi";
const FFMPEG_NVENC: &str = "h264_nvenc";
const FFMPEG_SOFTWARE: &str = "libx264";
const GSTREAMER_NVENC: &str = "nvh264enc";
const GSTREAMER_SOFTWARE: &str = "openh264enc";

#[must_use]
pub(super) fn va_nodes(system_root: &Path, render_nodes: &[RenderNode]) -> Vec<PathBuf> {
    let (boot_display, others): (Vec<&RenderNode>, Vec<&RenderNode>) = render_nodes
        .iter()
        .filter(|node| may_encode_through_va(node))
        .partition(|node| drives_the_boot_display(system_root, node));
    boot_display
        .into_iter()
        .chain(others)
        .map(|node| Path::new(DEVICE_NODES).join(&node.name))
        .collect()
}

fn may_encode_through_va(node: &RenderNode) -> bool {
    node.driver
        .as_deref()
        .is_none_or(|driver| !DRIVERS_WITHOUT_VA_ENCODING.contains(&driver))
}

fn drives_the_boot_display(system_root: &Path, node: &RenderNode) -> bool {
    let flag = sysfs::text(&node.device(system_root).join(BOOT_DISPLAY_FLAG));
    flag.as_deref() == Some(IS_BOOT_DISPLAY)
}

#[must_use]
pub(super) fn ffmpeg_va(nodes: &[PathBuf]) -> Vec<VideoEncoder> {
    let mut candidates = Vec::new();
    for node in nodes {
        for low_power in [false, true] {
            candidates.push(VideoEncoder::Va {
                encoder: FFMPEG_VA.to_string(),
                node: node.clone(),
                postproc: None,
                low_power,
            });
        }
    }
    candidates
}

#[must_use]
pub(super) fn gstreamer_va(
    nodes: &[PathBuf],
    plain_then_low_power: &[VaEncoder],
) -> Vec<VideoEncoder> {
    let mut candidates = Vec::new();
    for node in nodes {
        for element in plain_then_low_power {
            if element.node == *node {
                candidates.push(VideoEncoder::Va {
                    encoder: element.encoder.clone(),
                    node: node.clone(),
                    postproc: Some(element.postproc.clone()),
                    low_power: false,
                });
            }
        }
    }
    candidates
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "NVENC joins the order once it has encoded on an NVIDIA machine"
    )
)]
#[must_use]
pub(super) fn nvenc(family: Family, system_root: &Path) -> Option<VideoEncoder> {
    let encoder = match family {
        Family::Ffmpeg => FFMPEG_NVENC,
        Family::Gstreamer => GSTREAMER_NVENC,
    };
    nvidia_drives_a_display_device(system_root).then(|| VideoEncoder::Nvenc {
        encoder: encoder.to_string(),
    })
}

fn nvidia_drives_a_display_device(system_root: &Path) -> bool {
    sysfs::sorted_entries(&system_root.join(pci::FUNCTIONS))
        .iter()
        .any(|function| {
            pci::class_code(function)
                .is_some_and(|class| class >> BASE_CLASS_SHIFT == DISPLAY_BASE_CLASS)
                && sysfs::bound_driver(function).as_deref() == Some(NVIDIA_DRIVER)
        })
}

#[must_use]
pub(super) fn software(family: Family) -> VideoEncoder {
    let encoder = match family {
        Family::Ffmpeg => FFMPEG_SOFTWARE,
        Family::Gstreamer => GSTREAMER_SOFTWARE,
    };
    VideoEncoder::Software {
        encoder: encoder.to_string(),
    }
}
