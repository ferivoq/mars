use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::util::sysfs;

const GRAPHICS_CLASS: &str = "sys/class/drm";
const RENDER_NODE_PREFIX: &str = "renderD";
const DEVICE_LINK: &str = "device";
const VA_DRIVERS: &str = "usr/lib/dri";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RenderNode {
    pub(super) name: String,
    pub(super) driver: Option<String>,
}

impl RenderNode {
    #[must_use]
    pub(super) fn device(&self, system_root: &Path) -> PathBuf {
        system_root
            .join(GRAPHICS_CLASS)
            .join(&self.name)
            .join(DEVICE_LINK)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    pub(super) render_nodes: Vec<RenderNode>,
    va_drivers_changed: Option<SystemTime>,
}

impl Stamp {
    #[must_use]
    pub(super) fn read(system_root: &Path) -> Stamp {
        Stamp {
            render_nodes: render_nodes(system_root),
            va_drivers_changed: changed(&system_root.join(VA_DRIVERS)),
        }
    }
}

fn render_nodes(system_root: &Path) -> Vec<RenderNode> {
    sysfs::sorted_entries(&system_root.join(GRAPHICS_CLASS))
        .iter()
        .filter_map(|entry| render_node(entry))
        .collect()
}

fn render_node(entry: &Path) -> Option<RenderNode> {
    let name = entry.file_name()?.to_str()?;
    name.starts_with(RENDER_NODE_PREFIX).then(|| RenderNode {
        name: name.to_string(),
        driver: sysfs::bound_driver(&entry.join(DEVICE_LINK)),
    })
}

fn changed(folder: &Path) -> Option<SystemTime> {
    fs::metadata(folder).ok()?.modified().ok()
}
