use serde_json::{Value, json};

use super::knob::Knob;
use super::picture::Picture;
use crate::modules::theme::settings_file::CameraSetting;
use crate::util::named_presets::OwnPresets;

pub(super) const NATURAL: &str = "Natural";

struct BuiltIn {
    name: &'static str,
    changes: &'static [(Knob, i64)],
}

const BUILT_IN: [BuiltIn; 4] = [
    BuiltIn {
        name: NATURAL,
        changes: &[],
    },
    BuiltIn {
        name: "Warm",
        changes: &[
            (Knob::Warmth, 50),
            (Knob::Saturation, 105),
            (Knob::Skin, 20),
        ],
    },
    BuiltIn {
        name: "Soft",
        changes: &[(Knob::Sharpness, -50), (Knob::Skin, 30)],
    },
    BuiltIn {
        name: "Crisp",
        changes: &[
            (Knob::Sharpness, 40),
            (Knob::Contrast, 110),
            (Knob::Saturation, 105),
        ],
    },
];

pub(super) const BUILT_IN_NAMES: [&str; BUILT_IN.len()] = {
    let mut names = [""; BUILT_IN.len()];
    let mut at = 0;
    while at < names.len() {
        names[at] = BUILT_IN[at].name;
        at += 1;
    }
    names
};

#[must_use]
pub(super) fn own_presets(setting: &CameraSetting) -> OwnPresets<Picture> {
    let presets = setting
        .presets
        .iter()
        .filter(|(name, _)| !is_built_in(name))
        .map(|(name, numbers)| {
            let picture = Picture::from_numbers(numbers).with_old_exposure(numbers);
            (name.clone(), picture)
        })
        .collect();
    OwnPresets::new(presets, setting.order.clone())
}

fn is_built_in(name: &str) -> bool {
    BUILT_IN_NAMES
        .iter()
        .any(|built_in| built_in.eq_ignore_ascii_case(name))
}

#[must_use]
pub(super) fn every_preset(own: &OwnPresets<Picture>) -> Vec<(String, Picture)> {
    let built_in = BUILT_IN
        .iter()
        .map(|preset| (preset.name.to_string(), Picture::with(preset.changes)));
    let own = own
        .oldest_first()
        .into_iter()
        .map(|(name, picture)| (name.to_string(), *picture));
    built_in.chain(own).collect()
}

#[must_use]
pub(super) fn presets_json(own: &OwnPresets<Picture>) -> Vec<Value> {
    every_preset(own)
        .into_iter()
        .map(|(name, picture)| {
            json!({
                "own": own.get(&name).is_some(),
                "name": name,
                "values": picture.values_json(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn names(own: &[&str], order: &[&str]) -> Vec<String> {
        let setting = CameraSetting {
            presets: own
                .iter()
                .map(|name| ((*name).to_string(), BTreeMap::from([("warmth".into(), 10)])))
                .collect(),
            order: order.iter().map(ToString::to_string).collect(),
            ..CameraSetting::default()
        };
        every_preset(&own_presets(&setting))
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn built_ins_come_first_then_own_ones_in_their_order() {
        assert_eq!(
            names(&["Attic", "Desk"], &["Crisp", "Desk", "Cool", "Natural"]),
            ["Natural", "Warm", "Soft", "Crisp", "Desk", "Attic"]
        );
    }

    #[test]
    fn an_own_preset_with_a_built_in_name_is_ignored() {
        assert_eq!(names(&["warm"], &[]), BUILT_IN_NAMES);
    }
}
