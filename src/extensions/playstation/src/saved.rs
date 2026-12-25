use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::settings::Settings;

const FOLDER: &str = "mars/controllers";

#[must_use]
pub(super) fn folder() -> PathBuf {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|state| state.is_absolute());
    let state = state.unwrap_or_else(|| {
        let home = env::var_os("HOME").map(PathBuf::from);
        home.unwrap_or_default().join(".local/state")
    });
    state.join(FOLDER)
}

#[must_use]
pub(super) fn file_of(folder: &Path, address: &str) -> PathBuf {
    let name = address.to_uppercase().replace(':', "-");
    folder.join(format!("{name}.json"))
}

#[must_use]
pub(super) fn read(file: &Path) -> Option<Settings> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("reading a controller's settings: {error}");
            return None;
        }
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(settings) => Some(settings.within_limits()),
        Err(error) => {
            log::warn!("a controller's settings don't read: {error}");
            None
        }
    }
}

pub(super) fn write(file: &Path, settings: Settings) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let coming = file.with_extension("new");
    fs::write(&coming, serde_json::to_vec(&settings)?)?;
    fs::rename(coming, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::Colour;

    #[test]
    fn settings_come_back_as_written_and_none_are_none() {
        let folder = tempfile::tempdir().unwrap();
        let file = file_of(&folder.path().join("made"), "aa:bb:cc:00:11:22");
        assert!(file.ends_with("AA-BB-CC-00-11-22.json"));
        assert_eq!(read(&file), None);
        let settings = Settings {
            colour: Colour::Theme,
            vibration: 2,
            ..Settings::default()
        };
        write(&file, settings).unwrap();
        assert_eq!(read(&file), Some(settings));
    }

    #[test]
    fn a_file_of_an_older_mars_keeps_what_it_has_and_a_broken_one_is_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let file = file_of(folder.path(), "AA");
        fs::write(&file, r#"{"colour": "red", "brightness": 200}"#).unwrap();
        let settings = read(&file).unwrap();
        assert_eq!((settings.colour, settings.brightness), (Colour::Red, 20));
        fs::write(&file, "{").unwrap();
        assert_eq!(read(&file), None);
    }
}
