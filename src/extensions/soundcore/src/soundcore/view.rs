use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Soundcore;
use crate::equalizer;
use crate::model::Features;
use crate::modes::AMBIENT;
use crate::modes::SCENES;
use crate::modes::SoundModes;
use crate::state_layout::About;
use crate::state_layout::Settings;
use crate::switch::ModeSwitch;
use crate::switch::Switch;

const FIRMWARE_KEY: &str = "firmware";
const FIRMWARE_NAME: &str = "Firmware version";

impl Soundcore {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let held = self.features.zip(self.settings);
        let modes = held.map(|(_, settings)| settings.modes);
        let preset = held.and_then(|(_, settings)| settings.equalizer);
        let battery = self.battery.shown();
        json!({
            "link": self.link.word(),
            "battery": battery.levels(),
            "charging": battery.charging(),
            "noise": modes.map(|modes| chosen_among(AMBIENT, modes.ambient())),
            "anc_scene": modes.and_then(scene_view),
            "anc_level": held.and_then(|(features, settings)| level_view(&features, settings.modes)),
            "eq": preset.map(equalizer::view),
            "switches": held.map_or_else(Map::new, |(features, settings)| {
                switches_view(features.switches, &settings)
            }),
            "about": about_view(&self.about),
            "ringing": false,
        })
    }
}

fn chosen_among(table: &[Choice<u8>], wire: u8) -> Value {
    choices::table_view(table, |_| true, Some(wire), Held::Unnamed)
}

fn scene_view(modes: SoundModes) -> Option<Value> {
    Some(chosen_among(SCENES, modes.scene()?))
}

fn level_view(features: &Features, modes: SoundModes) -> Option<Value> {
    let strengths = features.manual_strengths;
    let strength = modes.manual_strength()?;
    let level = strength.checked_sub(1).filter(|level| *level < strengths);
    Some(json!({
        "value": level,
        "max": strengths.checked_sub(1)?,
    }))
}

fn switches_view(switches: &[Switch], settings: &Settings) -> Map<String, Value> {
    let modes = settings.modes;
    let reported = switches.iter().filter_map(|switch| {
        let on = match switch {
            Switch::Mode(ModeSwitch::AdaptiveAnc) => modes.adaptive(),
            Switch::Mode(ModeSwitch::WindNoise) => modes.wind_reduction(),
            Switch::Mode(ModeSwitch::VocalMode) => modes.vocal(),
            Switch::Flag(flag) => settings.flag(*flag),
        }?;
        Some((switch.word().to_string(), Value::Bool(on)))
    });
    reported.collect()
}

fn about_view(about: &About) -> Vec<Value> {
    let mut lines = Vec::new();
    match (about.firmware[0].as_deref(), about.firmware[1].as_deref()) {
        (Some(left), Some(right)) if left != right => {
            let left_key = format!("{FIRMWARE_KEY}_left");
            let right_key = format!("{FIRMWARE_KEY}_right");
            lines.push(about_line(
                &left_key,
                &format!("{FIRMWARE_NAME} (left)"),
                left,
            ));
            lines.push(about_line(
                &right_key,
                &format!("{FIRMWARE_NAME} (right)"),
                right,
            ));
        }
        (Some(both), _) | (None, Some(both)) => {
            lines.push(about_line(FIRMWARE_KEY, FIRMWARE_NAME, both));
        }
        (None, None) => {}
    }
    if let Some(serial) = &about.serial {
        lines.push(about_line("serial", "Serial number", serial));
    }
    lines
}

fn about_line(key: &str, name: &str, value: &str) -> Value {
    json!({"key": key, "name": name, "value": value})
}
