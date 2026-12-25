use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;

use mars_link_core::lock;
use serde::Deserialize;
use serde::Serialize;
use zbus::zvariant::Type;

use crate::files::downloads;
use crate::state_files::read_json;
use crate::state_files::write_private_json;

const KEPT_FILE: &str = "preferences.json";

type OnCopiesSwitched = Box<dyn Fn() + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    shares_copies: bool,
    direct_wifi: bool,
    received_folder: Option<PathBuf>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            shares_copies: true,
            direct_wifi: true,
            received_folder: None,
        }
    }
}

#[derive(Debug, PartialEq, Serialize, Type)]
pub(crate) struct PreferencesRow {
    shares_copies: bool,
    direct_wifi: bool,
    chosen_folder: String,
    usual_folder: String,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub(crate) enum FolderRefused {
    #[error("that isn't a folder")]
    NotAFolder,
    #[error("files can't be saved in that folder")]
    CantWrite,
}

#[derive(Clone)]
pub(crate) struct Preferences {
    file: PathBuf,
    kept: Arc<Mutex<Kept>>,
    on_copies_switched: Arc<OnceLock<OnCopiesSwitched>>,
}

impl Preferences {
    pub(crate) fn load(state_dir: &Path) -> Self {
        let file = state_dir.join(KEPT_FILE);
        let kept = read_json(&file)
            .inspect_err(|error| log::warn!("{KEPT_FILE} could not be read: {error}"))
            .ok()
            .flatten()
            .unwrap_or_default();
        Self {
            file,
            kept: Arc::new(Mutex::new(kept)),
            on_copies_switched: Arc::default(),
        }
    }

    pub(crate) fn on_copies_switched(&self, switched: impl Fn() + Send + Sync + 'static) {
        self.on_copies_switched.set(Box::new(switched)).ok();
    }

    pub(crate) fn shares_copies(&self) -> bool {
        lock(&self.kept).shares_copies
    }

    pub(crate) fn direct_wifi(&self) -> bool {
        lock(&self.kept).direct_wifi
    }

    pub(crate) fn received_folder(&self) -> Option<PathBuf> {
        let chosen = lock(&self.kept).received_folder.clone();
        chosen
            .filter(|folder| usable(folder).is_ok())
            .or_else(downloads::folder)
    }

    pub(crate) fn set_shares_copies(&self, on: bool) {
        self.change(|kept| kept.shares_copies = on);
        if let Some(switched) = self.on_copies_switched.get() {
            switched();
        }
    }

    pub(crate) fn set_direct_wifi(&self, on: bool) {
        self.change(|kept| kept.direct_wifi = on);
    }

    pub(crate) fn set_received_folder(&self, folder: &str) -> Result<(), FolderRefused> {
        let chosen = Some(PathBuf::from(folder)).filter(|folder| {
            !folder.as_os_str().is_empty() && downloads::folder().as_ref() != Some(folder)
        });
        if let Some(folder) = &chosen {
            usable(folder)?;
        }
        self.change(|kept| kept.received_folder = chosen);
        Ok(())
    }

    pub(crate) fn row(&self) -> PreferencesRow {
        let kept = lock(&self.kept);
        let named = |folder: Option<&Path>| {
            folder.map_or_else(String::new, |path| path.display().to_string())
        };
        PreferencesRow {
            shares_copies: kept.shares_copies,
            direct_wifi: kept.direct_wifi,
            chosen_folder: named(kept.received_folder.as_deref()),
            usual_folder: named(downloads::folder().as_deref()),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) {
        let mut kept = lock(&self.kept);
        change(&mut kept);
        if let Err(error) = write_private_json(&self.file, &*kept) {
            log::warn!("{KEPT_FILE} could not be written: {error}");
        }
    }
}

fn usable(folder: &Path) -> Result<(), FolderRefused> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(FolderRefused::NotAFolder);
    }
    rustix::fs::access(folder, rustix::fs::Access::WRITE_OK).map_err(|_| FolderRefused::CantWrite)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let name = format!("mars-link-preferences-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn everything_is_on_until_changed_and_changes_are_kept() {
        let dir = scratch("kept");
        let preferences = Preferences::load(&dir);
        assert!(preferences.shares_copies() && preferences.direct_wifi());
        preferences.set_shares_copies(false);
        preferences.set_direct_wifi(false);
        let again = Preferences::load(&dir);
        assert!(!again.shares_copies() && !again.direct_wifi());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_chosen_folder_is_used_while_it_is_there() {
        let dir = scratch("folder");
        let chosen = dir.join("From my phone");
        fs::create_dir(&chosen).unwrap();
        let preferences = Preferences::load(&dir);
        preferences
            .set_received_folder(chosen.to_str().unwrap())
            .unwrap();
        assert_eq!(preferences.received_folder(), Some(chosen.clone()));

        fs::remove_dir(&chosen).unwrap();
        assert_eq!(preferences.received_folder(), downloads::folder());
        assert_eq!(
            preferences.row().chosen_folder,
            chosen.display().to_string()
        );

        fs::create_dir(&chosen).unwrap();
        assert_eq!(preferences.received_folder(), Some(chosen));
        preferences.set_received_folder("").unwrap();
        assert_eq!(preferences.row().chosen_folder, "");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn something_that_is_no_folder_is_refused() {
        let dir = scratch("refused");
        let preferences = Preferences::load(&dir);
        let missing = dir.join("missing");
        assert_eq!(
            preferences.set_received_folder(missing.to_str().unwrap()),
            Err(FolderRefused::NotAFolder)
        );
        assert_eq!(
            preferences.set_received_folder("Downloads"),
            Err(FolderRefused::NotAFolder)
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
