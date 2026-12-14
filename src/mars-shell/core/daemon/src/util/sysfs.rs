use std::fs;
use std::path::Path;
use std::path::PathBuf;

use super::py;

const DRIVER_LINK: &str = "driver";

#[must_use]
pub fn text(path: &Path) -> Option<String> {
    Some(py::strip(&fs::read_to_string(path).ok()?).to_string())
}

#[must_use]
pub fn int(path: &Path) -> Option<i64> {
    py::int(&fs::read_to_string(path).ok()?)
}

#[must_use]
pub fn bound_driver(device: &Path) -> Option<String> {
    let target = fs::read_link(device.join(DRIVER_LINK)).ok()?;
    Some(target.file_name()?.to_str()?.to_string())
}

#[must_use]
pub fn sorted_entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    entries
}
