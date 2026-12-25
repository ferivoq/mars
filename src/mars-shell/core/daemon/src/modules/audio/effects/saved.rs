use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::process;

use serde::{Deserialize, Serialize};

use super::rack::{Preset, Stage};
use crate::util::named_presets::{OwnPresets, PresetError, ShownPreset, shown_preset};

const LOUDEST_ALLOWED: f64 = 1.53;
const NO_PRESET: &str = "";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Tuning {
    pub preset: String,
    pub rack: Vec<Stage>,
    pub balance: f64,
    pub loud: bool,
    pub boost: f64,
    pub hear: bool,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning {
            preset: Preset::Flat.to_string(),
            rack: Vec::new(),
            balance: 0.0,
            loud: false,
            boost: 0.0,
            hear: false,
        }
    }
}

impl Tuning {
    #[must_use]
    pub(super) fn loudest(&self) -> f64 {
        if self.loud { LOUDEST_ALLOWED } else { 1.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Saved {
    devices: BTreeMap<String, Tuning>,
    #[serde(flatten)]
    own: OwnPresets<Vec<Stage>>,
}

fn with_built_in_names<R>(read: impl FnOnce(&[&str]) -> R) -> R {
    let names = Preset::ALL.map(|preset| preset.to_string());
    read(&names.each_ref().map(String::as_str))
}

impl Saved {
    pub(super) fn load(path: &Path) -> Saved {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temporary = path.with_extension(format!("{}.tmp", process::id()));
        fs::write(&temporary, text)?;
        fs::rename(&temporary, path)
    }

    #[must_use]
    pub(super) fn tuning(&self, device: &str) -> Tuning {
        self.devices.get(device).cloned().unwrap_or_default()
    }

    pub(super) fn keep(&mut self, device: String, tuning: Tuning) {
        if tuning == Tuning::default() {
            self.devices.remove(&device);
        } else {
            self.devices.insert(device, tuning);
        }
    }

    #[must_use]
    pub(super) fn preset_rack(&self, name: &str) -> Option<Vec<Stage>> {
        match name.parse::<Preset>() {
            Ok(preset) => Some(preset.rack()),
            Err(_) => self.own.get(name).cloned(),
        }
    }

    #[must_use]
    pub(super) fn shown_preset(&self, tuning: &Tuning) -> ShownPreset {
        let built_in = Preset::ALL
            .iter()
            .map(|preset| (preset.to_string(), preset.rack()));
        let own = self
            .own
            .oldest_first()
            .into_iter()
            .map(|(name, rack)| (name.to_string(), rack.clone()));
        let presets: Vec<(String, Vec<Stage>)> = built_in.chain(own).collect();
        shown_preset(&tuning.preset, &tuning.rack, &presets)
    }

    #[must_use]
    pub(super) fn own_presets(&self) -> Vec<String> {
        self.own.names()
    }

    pub(super) fn save_preset(&mut self, name: &str, device: &str) -> Result<(), PresetError> {
        let mut tuning = self.tuning(device);
        let rack = tuning.rack.clone();
        tuning.preset = with_built_in_names(|built_in| self.own.save(name, built_in, rack))?;
        self.keep(device.to_string(), tuning);
        Ok(())
    }

    pub(super) fn update_preset(&mut self, name: &str, device: &str) -> Result<(), PresetError> {
        let mut tuning = self.tuning(device);
        self.own.update(name, tuning.rack.clone())?;
        tuning.preset = name.to_string();
        self.keep(device.to_string(), tuning);
        Ok(())
    }

    pub(super) fn rename_preset(&mut self, name: &str, to: &str) -> Result<(), PresetError> {
        let renamed = with_built_in_names(|built_in| self.own.rename(name, to, built_in))?;
        self.devices_follow(name, &renamed);
        Ok(())
    }

    pub(super) fn forget_preset(&mut self, name: &str) -> Result<(), PresetError> {
        self.own.forget(name)?;
        self.devices_follow(name, NO_PRESET);
        Ok(())
    }

    fn devices_follow(&mut self, preset: &str, now: &str) {
        for tuning in self.devices.values_mut() {
            if tuning.preset == preset {
                tuning.preset = now.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEAKER: &str = "speaker";

    fn tuned_like(preset: Preset) -> Saved {
        let mut saved = Saved::default();
        let tuning = Tuning {
            preset: preset.to_string(),
            rack: preset.rack(),
            ..Tuning::default()
        };
        saved.keep(SPEAKER.into(), tuning);
        saved
    }

    #[test]
    fn an_own_preset_is_found_by_name_and_a_built_in_wins() {
        let saved: Saved =
            serde_json::from_str(r#"{"presets": {"Desk": [], "warm": []}, "order": ["warm"]}"#)
                .unwrap();
        assert_eq!(saved.preset_rack("Desk"), Some(Vec::new()));
        assert_eq!(saved.preset_rack("warm"), Some(Preset::Warm.rack()));
        assert_eq!(saved.preset_rack("gone"), None);
    }

    #[test]
    fn the_file_keeps_its_layout() {
        let mut saved = tuned_like(Preset::Clear);
        saved.save_preset("Desk", SPEAKER).unwrap();
        let written = serde_json::to_value(&saved).unwrap();
        assert_eq!(written["order"], serde_json::json!(["Desk"]));
        assert!(written["presets"]["Desk"].is_array());
        assert_eq!(written["devices"][SPEAKER]["preset"], "Desk");
        assert_eq!(serde_json::from_value::<Saved>(written).unwrap(), saved);
    }

    #[test]
    fn devices_follow_a_renamed_preset_and_keep_their_sound_without_a_forgotten_one() {
        let mut saved = tuned_like(Preset::Clear);
        saved.save_preset("Desk", SPEAKER).unwrap();
        saved.rename_preset("Desk", "Loft").unwrap();
        assert_eq!(saved.tuning(SPEAKER).preset, "Loft");
        saved.forget_preset("Loft").unwrap();
        let tuning = saved.tuning(SPEAKER);
        assert_eq!(tuning.rack, Preset::Clear.rack());
        assert_eq!(
            saved.shown_preset(&tuning).name,
            Some("clear".to_string()),
            "its rack is a built-in's"
        );
    }

    #[test]
    fn a_tuning_back_to_flat_is_not_kept() {
        let mut saved = Saved::default();
        saved.keep(SPEAKER.into(), Tuning::default());
        assert!(saved.devices.is_empty());
    }
}
