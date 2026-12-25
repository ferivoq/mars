use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::installing::INCOMING;
use super::yours;
use crate::util::fontconfig;

fn names_in(folder: &Path) -> io::Result<Vec<String>> {
    match fs::read_dir(folder) {
        Ok(entries) => Ok(entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn is_unfinished(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(&format!(".{INCOMING}"))
}

async fn files_except(folder: &Path, in_use: &BTreeSet<String>) -> Vec<PathBuf> {
    let read = folder.to_path_buf();
    let names = tokio::task::spawn_blocking(move || names_in(&read))
        .await
        .map_err(io::Error::from)
        .and_then(|names| names)
        .inspect_err(|error| log::warn!("{}: {error}", folder.display()))
        .unwrap_or_default();
    names
        .into_iter()
        .filter(|name| !in_use.contains(name))
        .map(|name| folder.join(name))
        .collect()
}

pub(super) async fn unfinished_and_namesakes_removed(
    folder: &Path,
    in_use: &BTreeSet<String>,
    family: Option<&str>,
) {
    for file in files_except(folder, in_use).await {
        let unfinished = file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_unfinished);
        if unfinished
            || (family.is_some() && fontconfig::font_family(&file).await.as_deref() == family)
        {
            yours::removed(&file).await;
        }
    }
}

#[must_use]
pub(super) async fn all_removed(folder: &Path, in_use: &BTreeSet<String>) -> usize {
    let replaced = files_except(folder, in_use).await;
    for file in &replaced {
        yours::removed(file).await;
    }
    replaced.len()
}
