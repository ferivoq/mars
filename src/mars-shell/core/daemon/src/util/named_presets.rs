use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::mailbox::CmdError;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PresetError {
    #[error("Give it a name.")]
    Unnamed,
    #[error("“{0}” is a built-in preset.")]
    BuiltIn(String),
    #[error("You already have “{0}”.")]
    Taken(String),
    #[error("There’s no preset of yours named “{0}”.")]
    NotYours(String),
    #[error("There’s nothing to undo.")]
    NothingToUndo,
}

impl From<PresetError> for CmdError {
    fn from(error: PresetError) -> CmdError {
        let code = match error {
            PresetError::Unnamed => "bad_request",
            PresetError::BuiltIn(_) | PresetError::Taken(_) => "exists",
            PresetError::NotYours(_) | PresetError::NothingToUndo => "not_found",
        };
        CmdError::new(code, error.to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, bound(deserialize = "T: Deserialize<'de>"))]
pub struct OwnPresets<T> {
    presets: BTreeMap<String, T>,
    order: Vec<String>,
}

impl<T> Default for OwnPresets<T> {
    fn default() -> OwnPresets<T> {
        OwnPresets {
            presets: BTreeMap::new(),
            order: Vec::new(),
        }
    }
}

fn same_name(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

impl<T> OwnPresets<T> {
    #[must_use]
    pub fn new(presets: BTreeMap<String, T>, order: Vec<String>) -> OwnPresets<T> {
        OwnPresets { presets, order }
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&T> {
        self.presets.get(name)
    }

    #[must_use]
    pub fn oldest_first(&self) -> Vec<(&str, &T)> {
        let mut presets: Vec<(&str, &T)> = self
            .presets
            .iter()
            .map(|(name, preset)| (name.as_str(), preset))
            .collect();
        presets.sort_by_key(|(name, _)| {
            let place = self.order.iter().position(|placed| placed == name);
            place.unwrap_or(self.order.len())
        });
        presets
    }

    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.oldest_first()
            .into_iter()
            .map(|(name, _)| name.to_string())
            .collect()
    }

    fn free_name<'name>(
        &self,
        name: &'name str,
        built_in: &[&str],
        renamed: Option<&str>,
    ) -> Result<&'name str, PresetError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PresetError::Unnamed);
        }
        if built_in.iter().any(|taken| same_name(taken, name)) {
            return Err(PresetError::BuiltIn(name.to_string()));
        }
        let taken = self
            .presets
            .keys()
            .find(|taken| Some(taken.as_str()) != renamed && same_name(taken, name));
        match taken {
            Some(taken) => Err(PresetError::Taken(taken.clone())),
            None => Ok(name),
        }
    }

    pub fn save(
        &mut self,
        name: &str,
        built_in: &[&str],
        preset: T,
    ) -> Result<String, PresetError> {
        let name = self.free_name(name, built_in, None)?.to_string();
        self.order = self.names();
        self.order.push(name.clone());
        self.presets.insert(name.clone(), preset);
        Ok(name)
    }

    pub fn update(&mut self, name: &str, preset: T) -> Result<(), PresetError> {
        let kept = self
            .presets
            .get_mut(name)
            .ok_or_else(|| PresetError::NotYours(name.to_string()))?;
        *kept = preset;
        Ok(())
    }

    pub fn rename(
        &mut self,
        name: &str,
        to: &str,
        built_in: &[&str],
    ) -> Result<String, PresetError> {
        if !self.presets.contains_key(name) {
            return Err(PresetError::NotYours(name.to_string()));
        }
        let to = self.free_name(to, built_in, Some(name))?.to_string();
        self.order = self.names();
        for placed in &mut self.order {
            if placed == name {
                placed.clone_from(&to);
            }
        }
        if let Some(preset) = self.presets.remove(name) {
            self.presets.insert(to.clone(), preset);
        }
        Ok(to)
    }

    pub fn forget(&mut self, name: &str) -> Result<(), PresetError> {
        self.presets
            .remove(name)
            .ok_or_else(|| PresetError::NotYours(name.to_string()))?;
        self.order = self.names();
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownPreset {
    pub name: Option<String>,
    pub edited: bool,
}

#[must_use]
pub fn shown_preset<T: PartialEq>(
    chosen: &str,
    current: &T,
    presets: &[(String, T)],
) -> ShownPreset {
    if let Some((name, preset)) = presets.iter().find(|(name, _)| name == chosen) {
        return ShownPreset {
            name: Some(name.clone()),
            edited: preset != current,
        };
    }
    let matching = presets.iter().find(|(_, preset)| preset == current);
    ShownPreset {
        name: matching.map(|(name, _)| name.clone()),
        edited: matching.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILT_IN: [&str; 2] = ["Warm", "Flat"];

    fn own(names: &[&str]) -> OwnPresets<i64> {
        let mut presets = OwnPresets::default();
        for (value, name) in (1..).zip(names) {
            presets.save(name, &BUILT_IN, value).unwrap();
        }
        presets
    }

    #[test]
    fn own_presets_list_in_the_order_they_were_made() {
        let mut presets = own(&["Desk", "Attic", "Cellar"]);
        assert_eq!(presets.names(), ["Desk", "Attic", "Cellar"]);
        presets.forget("Attic").unwrap();
        presets.save("Attic", &BUILT_IN, 9).unwrap();
        assert_eq!(presets.names(), ["Desk", "Cellar", "Attic"]);
    }

    #[test]
    fn an_older_order_naming_built_ins_and_missing_new_ones_still_reads() {
        let presets = OwnPresets::new(
            BTreeMap::from([("Attic".to_string(), 1), ("Desk".to_string(), 2)]),
            vec!["Warm".to_string(), "Desk".to_string()],
        );
        assert_eq!(presets.names(), ["Desk", "Attic"]);
    }

    #[test]
    fn a_taken_or_empty_name_is_refused_and_replaces_nothing() {
        let mut presets = own(&["Desk"]);
        assert_eq!(
            presets.save(" desk ", &BUILT_IN, 7),
            Err(PresetError::Taken("Desk".into()))
        );
        assert_eq!(
            presets.save("FLAT", &BUILT_IN, 7),
            Err(PresetError::BuiltIn("FLAT".into()))
        );
        assert_eq!(presets.save("  ", &BUILT_IN, 7), Err(PresetError::Unnamed));
        assert_eq!(presets, own(&["Desk"]));
    }

    #[test]
    fn a_renamed_preset_keeps_its_place_and_may_only_change_its_case() {
        let mut presets = own(&["Desk", "Attic"]);
        assert_eq!(presets.rename("Desk", " desk", &BUILT_IN).unwrap(), "desk");
        assert_eq!(presets.names(), ["desk", "Attic"]);
        assert_eq!(presets.get("desk"), Some(&1));
        assert_eq!(
            presets.rename("desk", "attic", &BUILT_IN),
            Err(PresetError::Taken("Attic".into()))
        );
        assert_eq!(
            presets.rename("Gone", "Loft", &BUILT_IN),
            Err(PresetError::NotYours("Gone".into()))
        );
    }

    #[test]
    fn only_own_presets_are_updated() {
        let mut presets = own(&["Desk"]);
        presets.update("Desk", 5).unwrap();
        assert_eq!(presets.get("Desk"), Some(&5));
        assert_eq!(
            presets.update("Warm", 5),
            Err(PresetError::NotYours("Warm".into()))
        );
    }

    #[test]
    fn the_shown_preset_is_the_chosen_one_else_the_first_that_matches() {
        let presets = [("Warm".to_string(), 1), ("Desk".to_string(), 2)];
        let shown = |chosen, current| {
            let shown = shown_preset(chosen, &current, &presets);
            (shown.name, shown.edited)
        };
        assert_eq!(shown("Desk", 2), (Some("Desk".into()), false));
        assert_eq!(shown("Desk", 1), (Some("Desk".into()), true));
        assert_eq!(shown("Gone", 1), (Some("Warm".into()), false));
        assert_eq!(shown("Gone", 9), (None, true));
    }
}
