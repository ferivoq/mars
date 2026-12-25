use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tokio::task;

use super::va_elements::{self, INSPECT_LIMIT, REGISTRY_SCAN_LIMIT};
use crate::util::sysfs;
use crate::util::xdg;

const REGISTRY_VARIABLE: &str = "GST_REGISTRY";
const REGISTRY_FOLDER: &str = "gstreamer-1.0";
const REGISTRY_FILE_PREFIX: &str = "registry.";
const REGISTRY_FILE_SUFFIX: &str = ".bin";

pub(super) async fn lists_element(element: &str) -> bool {
    if va_elements::inspected(element, INSPECT_LIMIT)
        .await
        .is_some()
    {
        return true;
    }
    log::info!("video encoder: GStreamer's registry has no {element}: rebuilding it");
    task::spawn_blocking(remove_registry)
        .await
        .expect("removing files never panics");
    va_elements::inspected(element, REGISTRY_SCAN_LIMIT)
        .await
        .is_some()
}

fn remove_registry() {
    for file in registry_files() {
        match fs::remove_file(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => log::warn!("video encoder: {}: {error}", file.display()),
        }
    }
}

fn registry_files() -> Vec<PathBuf> {
    if let Some(file) = env::var_os(REGISTRY_VARIABLE).filter(|file| !file.is_empty()) {
        return vec![PathBuf::from(file)];
    }
    sysfs::sorted_entries(&xdg::cache().join(REGISTRY_FOLDER))
        .into_iter()
        .filter(|file| is_a_registry_file(file))
        .collect()
}

fn is_a_registry_file(file: &Path) -> bool {
    file.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.starts_with(REGISTRY_FILE_PREFIX) && name.ends_with(REGISTRY_FILE_SUFFIX)
        })
}
