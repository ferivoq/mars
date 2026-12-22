use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;
use thiserror::Error;

use crate::hub::Hub;
use crate::util::atomic_file::{Link, write_atomically};

const POST: &str = "notify.post";

#[derive(Clone, Debug)]
pub struct OfferedRecord {
    path: PathBuf,
}

#[derive(Debug, Error)]
#[error("reading {}: {source}", path.display())]
pub struct RecordUnreadable {
    path: PathBuf,
    source: io::Error,
}

impl OfferedRecord {
    #[must_use]
    pub fn at(path: PathBuf) -> OfferedRecord {
        OfferedRecord { path }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read(&self) -> Result<BTreeSet<String>, RecordUnreadable> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Ok(text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(String::from)
                .collect()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
            Err(source) => Err(RecordUnreadable {
                path: self.path.clone(),
                source,
            }),
        }
    }

    pub fn remember(
        &self,
        before: &BTreeSet<String>,
        offered: &BTreeSet<String>,
    ) -> io::Result<()> {
        if offered.is_subset(before) {
            return Ok(());
        }
        let mut text = String::new();
        for id in before.union(offered) {
            text.push_str(id);
            text.push('\n');
        }
        write_atomically(&self.path, text.as_bytes(), Link::Replace)
    }
}

pub async fn note_posted(hub: &Hub, note: Value, offering: &str) -> bool {
    match hub.ask(POST, note).await {
        Ok(Ok(_)) => true,
        Ok(Err(error)) => {
            log::info!("{offering}: {}", error.msg);
            false
        }
        Err(_) => {
            log::info!("{offering}: notify gave no answer");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str) -> OfferedRecord {
        let folder =
            std::env::temp_dir().join(format!("mars-core-offered-{}-{name}", std::process::id()));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        OfferedRecord::at(folder.join("state/offered"))
    }

    fn ids(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_record_that_was_never_written_holds_nothing() {
        assert!(record("missing").read().unwrap().is_empty());
    }

    #[test]
    fn what_is_remembered_is_added_to_what_was_there_one_id_per_line() {
        let record = record("added");
        record.remember(&BTreeSet::new(), &ids(&["b"])).unwrap();
        let before = record.read().unwrap();
        record.remember(&before, &ids(&["a", "b"])).unwrap();
        assert_eq!(fs::read_to_string(record.path()).unwrap(), "a\nb\n");
        assert_eq!(record.read().unwrap(), ids(&["a", "b"]));
    }

    #[test]
    fn nothing_new_to_remember_writes_nothing() {
        let record = record("nothing-new");
        record.remember(&ids(&["a"]), &ids(&["a"])).unwrap();
        assert!(!record.path().exists());
    }

    #[test]
    fn a_record_that_is_there_but_can_not_be_read_is_an_error() {
        let record = record("unreadable");
        fs::create_dir_all(record.path()).unwrap();
        let unreadable = record.read().unwrap_err();
        assert!(unreadable.to_string().contains("offered"), "{unreadable}");
    }
}
