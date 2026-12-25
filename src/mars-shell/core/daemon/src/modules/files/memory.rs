use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};

use crate::util::atomic_file::{Link, write_atomically};
use crate::util::{wire_path, xdg};

pub(super) const CHOICES_TOPIC: &str = "files.choices/all";

const MOST_APPS: usize = 64;
const MOST_VIEWS: usize = 256;
const MOST_FOLDERS: usize = 16;
const DEFAULT_VIEW: &str = "list";
const DEFAULT_ORDER: &str = "name";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SortedIn {
    Picker,
    Explorer,
}

impl FromStr for SortedIn {
    type Err = ();

    fn from_str(text: &str) -> Result<SortedIn, ()> {
        match text {
            "picker" => Ok(SortedIn::Picker),
            "explorer" => Ok(SortedIn::Explorer),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct AppMemory {
    #[serde(default, with = "wire_path::maybe")]
    pub folder: Option<PathBuf>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub used: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct FolderUse {
    #[serde(with = "wire_path::one")]
    path: PathBuf,
    used: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Views(Vec<(String, String)>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Memory {
    #[serde(default)]
    apps: BTreeMap<String, AppMemory>,
    #[serde(default)]
    views: Views,
    #[serde(default)]
    folders: Vec<FolderUse>,
    #[serde(default = "default_order")]
    order: String,
    #[serde(default = "default_order")]
    explorer_order: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    preview: bool,
}

fn default_order() -> String {
    DEFAULT_ORDER.to_string()
}

impl Default for Memory {
    fn default() -> Memory {
        Memory {
            apps: BTreeMap::new(),
            views: Views::default(),
            folders: Vec::new(),
            order: default_order(),
            explorer_order: default_order(),
            hidden: false,
            preview: false,
        }
    }
}

#[must_use]
pub(super) fn file() -> PathBuf {
    xdg::state().join("mars/picker.json")
}

fn set_aside(path: &Path, error: &serde_json::Error) -> io::Result<Memory> {
    let broken = path.with_extension("json.broken");
    fs::rename(path, &broken)?;
    log::warn!(
        "files: {} doesn't parse ({error}); it is now {}",
        path.display(),
        broken.display()
    );
    Ok(Memory::default())
}

impl Memory {
    pub(super) fn read(path: &Path) -> io::Result<Memory> {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).or_else(|error| set_aside(path, &error)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Memory::default()),
            Err(error) => Err(error),
        }
    }

    pub(super) fn write(&self, path: &Path) -> io::Result<()> {
        let text = serde_json::to_string(self).map_err(io::Error::other)?;
        write_atomically(path, text.as_bytes(), Link::Replace)
    }

    #[must_use]
    pub(super) fn app(&self, key: &str) -> Option<&AppMemory> {
        self.apps.get(key)
    }

    pub(super) fn remember_app(&mut self, key: &str, app: AppMemory) {
        self.apps.insert(key.to_string(), app);
        while self.apps.len() > MOST_APPS {
            let oldest = self
                .apps
                .iter()
                .min_by_key(|(_, app)| app.used)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                self.apps.remove(&oldest);
            }
        }
    }

    pub(super) fn remember_folder(&mut self, path: &Path, used: i64) {
        self.folders.retain(|known| known.path != path);
        self.folders.insert(
            0,
            FolderUse {
                path: path.to_path_buf(),
                used,
            },
        );
        self.folders.truncate(MOST_FOLDERS);
    }

    #[must_use]
    pub(super) fn recent_folders(&self) -> Vec<PathBuf> {
        self.folders
            .iter()
            .map(|known| known.path.clone())
            .collect()
    }

    #[must_use]
    pub(super) fn view(&self, folder: &str) -> &str {
        self.views
            .0
            .iter()
            .find(|(path, _)| path == folder)
            .map_or(DEFAULT_VIEW, |(_, view)| view.as_str())
    }

    pub(super) fn set_view(&mut self, folder: &str, view: &str) {
        self.views.0.retain(|(path, _)| path != folder);
        self.views.0.push((folder.to_string(), view.to_string()));
        let over = self.views.0.len().saturating_sub(MOST_VIEWS);
        self.views.0.drain(..over);
    }

    #[must_use]
    pub(super) fn order(&self, sorted_in: SortedIn) -> &str {
        match sorted_in {
            SortedIn::Picker => &self.order,
            SortedIn::Explorer => &self.explorer_order,
        }
    }

    pub(super) fn set_order(&mut self, sorted_in: SortedIn, order: &str) {
        let remembered = match sorted_in {
            SortedIn::Picker => &mut self.order,
            SortedIn::Explorer => &mut self.explorer_order,
        };
        order.clone_into(remembered);
    }

    #[must_use]
    pub(super) fn hidden_shown(&self) -> bool {
        self.hidden
    }

    pub(super) fn set_hidden_shown(&mut self, shown: bool) {
        self.hidden = shown;
    }

    pub(super) fn set_preview_shown(&mut self, shown: bool) {
        self.preview = shown;
    }

    #[must_use]
    pub(super) fn explorer_choices(&self) -> Value {
        json!({
            "order": self.order(SortedIn::Explorer),
            "hidden": self.hidden,
            "preview": self.preview,
        })
    }
}

impl Serialize for Views {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (folder, view) in &self.0 {
            map.serialize_entry(folder, view)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Views {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Views, D::Error> {
        deserializer.deserialize_map(ViewsInFileOrder)
    }
}

struct ViewsInFileOrder;

impl<'de> Visitor<'de> for ViewsInFileOrder {
    type Value = Views;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object of folder paths to views")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut access: M) -> Result<Views, M::Error> {
        let mut views = Vec::new();
        while let Some(entry) = access.next_entry::<String, String>()? {
            views.push(entry);
        }
        Ok(Views(views))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("mars-files-memory-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder.join("picker.json")
    }

    #[test]
    fn the_picker_and_the_explorer_keep_their_own_order() {
        let file = scratch("orders");
        let mut memory = Memory::default();
        memory.set_order(SortedIn::Explorer, "size-desc");
        memory.set_preview_shown(true);
        assert_eq!(memory.order(SortedIn::Picker), DEFAULT_ORDER);
        memory.set_order(SortedIn::Picker, "kind");
        memory.write(&file).unwrap();
        let back = Memory::read(&file).unwrap();
        assert_eq!(back, memory);
        assert_eq!(back.order(SortedIn::Picker), "kind");
        assert_eq!(
            back.explorer_choices(),
            json!({"order": "size-desc", "hidden": false, "preview": true})
        );
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_order_saved_before_there_were_two_stays_the_pickers() {
        let file = scratch("old");
        let old = r#"{"apps": {}, "views": {"/a": "grid"}, "folders": [], "order": "modified-desc", "hidden": true}"#;
        fs::write(&file, old).unwrap();
        let memory = Memory::read(&file).unwrap();
        assert_eq!(memory.order(SortedIn::Picker), "modified-desc");
        assert_eq!(memory.view("/a"), "grid");
        assert_eq!(
            memory.explorer_choices(),
            json!({"order": "name", "hidden": true, "preview": false})
        );
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_that_does_not_parse_is_set_aside_and_one_that_cannot_be_read_is_an_error() {
        const CUT_SHORT: &str = r#"{"order": "kind", "hid"#;
        let file = scratch("errors");
        assert_eq!(Memory::read(&file).unwrap(), Memory::default());
        fs::write(&file, CUT_SHORT).unwrap();
        assert_eq!(Memory::read(&file).unwrap(), Memory::default());
        assert!(!file.exists());
        let broken = file.with_file_name("picker.json.broken");
        assert_eq!(fs::read_to_string(broken).unwrap(), CUT_SHORT);
        fs::create_dir(&file).unwrap();
        assert!(Memory::read(&file).is_err());
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn views_keep_their_order_and_the_oldest_goes_first() {
        let mut memory = Memory::default();
        for at in 0..=MOST_VIEWS {
            memory.set_view(&format!("/f{at}"), "grid");
        }
        memory.set_view("/f1", "columns");
        let text = serde_json::to_string(&memory).unwrap();
        let back: Memory = serde_json::from_str(&text).unwrap();
        assert_eq!(back, memory);
        assert_eq!(back.view("/f0"), DEFAULT_VIEW);
        assert_eq!(back.views.0.last().unwrap().0, "/f1");
        assert_eq!(back.views.0.len(), MOST_VIEWS);
    }

    #[test]
    fn folders_come_newest_first_without_repeats_and_stop_at_the_cap() {
        let mut memory = Memory::default();
        for at in 0..=MOST_FOLDERS {
            memory.remember_folder(Path::new(&format!("/f{at}")), 1);
        }
        memory.remember_folder(Path::new("/f3"), 2);
        let folders = memory.recent_folders();
        assert_eq!(folders.len(), MOST_FOLDERS);
        assert_eq!(folders[0], Path::new("/f3"));
        assert_eq!(folders[1], Path::new(&format!("/f{MOST_FOLDERS}")));
        assert!(!folders.contains(&PathBuf::from("/f0")));
    }

    #[test]
    fn the_least_recently_used_app_is_forgotten() {
        let mut memory = Memory::default();
        for used in 0..=i64::try_from(MOST_APPS).unwrap() {
            let app = AppMemory {
                used: used + 10,
                ..AppMemory::default()
            };
            memory.remember_app(&format!("app:{used}"), app);
        }
        assert!(memory.app("app:0").is_none());
        assert!(memory.app("app:1").is_some());
    }
}
