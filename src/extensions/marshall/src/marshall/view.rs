use mars_ext_accessory::Battery;
use mars_ext_accessory::Cell;
use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Marshall;
use super::controls::Controls;
use crate::about;
use crate::characteristic::Characteristic;
use crate::custom_eq;
use crate::custom_eq::Band;
use crate::equalizer;
use crate::equalizer::Equalizer;
use crate::noise;
use crate::pick;
use crate::placement::PLACEMENTS;
use crate::preservation;
use crate::stack::Stack;
use crate::switch::Switch;
use crate::tone::TONES;
use crate::two_band;

const FULL_BATTERY: u8 = 100;

impl Marshall {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let shown = self.controls();
        let battery = self.battery();
        let level_of = |level| level_view(level, two_band::HIGHEST);
        let mut entry = json!({
            "link": self.link.word(),
            "battery": battery.levels(),
            "charging": battery.charging(),
            "tone": pick_view(TONES, shown.tone),
            "noise": pick_view(noise::MODES, shown.noise),
            "anc_level": self.level_in(shown.noise, noise::CANCELLING, Characteristic::Cancelling),
            "transparency_level":
                self.level_in(shown.noise, noise::TRANSPARENCY, Characteristic::Transparency),
            "bass": shown.bands.map(|bands| level_of(bands.bass)),
            "treble": shown.bands.map(|bands| level_of(bands.treble)),
            "eq": shown.equalizer.and_then(preset_view),
            "eq_slot": shown.equalizer.and_then(slot_view),
            "eq_bands": shown.equalizer.and_then(|equalizer| self.bands_view(equalizer)),
            "placement": pick_view(PLACEMENTS, shown.placement),
            "battery_preservation": pick_view(preservation::LEVELS, shown.preserved),
            "switches": switches_view(shown),
            "about": self.about_view(),
            "ringing": false,
        });
        if let Some(message) = shown.stack.and_then(Stack::trouble) {
            entry["refused"] = json!({"control": Switch::Stack.word(), "message": message});
        }
        entry
    }

    fn battery(&self) -> Battery {
        let cell = |characteristic| {
            let level = self.readings.value(characteristic);
            let level = level.and_then(|level| pick::level(level, FULL_BATTERY))?;
            Some(Cell {
                level,
                charging: false,
            })
        };
        Battery {
            single: cell(Characteristic::Battery),
            left: cell(Characteristic::LeftBattery),
            right: cell(Characteristic::RightBattery),
            case: cell(Characteristic::CaseBattery),
        }
    }

    fn level_in(&self, mode: Option<u8>, shown_in: u8, levels: Characteristic) -> Option<Value> {
        if mode != Some(shown_in) {
            return None;
        }
        let level = self.readings.value(levels);
        let level = level.and_then(|level| pick::level(level, noise::HIGHEST_LEVEL))?;
        Some(level_view(level, noise::HIGHEST_LEVEL))
    }

    fn bands_view(&self, equalizer: Equalizer) -> Option<Value> {
        if !equalizer.is_custom() {
            return None;
        }
        let levels = self.readings.value(Characteristic::CustomEq);
        let levels = levels.and_then(custom_eq::read)?;
        let bands = Band::ALL.into_iter().zip(levels).map(|(band, level)| {
            json!({
                "control": band.word(),
                "name": band.name(),
                "value": level,
                "max": custom_eq::HIGHEST,
            })
        });
        Some(bands.collect())
    }

    fn about_view(&self) -> Vec<Value> {
        let lines = [
            (Characteristic::Model, "model", "Model"),
            (Characteristic::Firmware, "firmware", "Firmware version"),
        ];
        let lines = lines.into_iter().filter_map(|(characteristic, key, name)| {
            let value = self.readings.value(characteristic);
            let value = value.and_then(about::text)?;
            Some(json!({"key": key, "name": name, "value": value}))
        });
        lines.collect()
    }
}

fn switches_view(shown: Controls) -> Map<String, Value> {
    let switches = Switch::ALL.into_iter().filter_map(|switch| {
        let on = match switch {
            Switch::Stack => shown.stack.map(Stack::is_on),
            Switch::NightMode => shown.night_mode,
            Switch::TouchLock => shown.touch_lock,
        };
        Some((switch.word().to_string(), Value::Bool(on?)))
    });
    switches.collect()
}

fn pick_view(table: &[Choice<u8>], held: Option<u8>) -> Option<Value> {
    held.map(|held| pick::view(table, held))
}

fn level_view(level: u8, highest: u8) -> Value {
    json!({"value": level, "max": highest})
}

fn preset_view(equalizer: Equalizer) -> Option<Value> {
    let offered = |preset: &_| equalizer.offers(preset);
    let held = Some(equalizer.preset);
    let view = choices::table_view(equalizer.presets, offered, held, Held::Unreported);
    equalizer.takes_a_preset().then_some(view)
}

fn slot_view(equalizer: Equalizer) -> Option<Value> {
    let offered = |slot: &_| equalizer.has_slot(slot);
    let held = Some(equalizer.active);
    let view = choices::table_view(equalizer::SLOTS, offered, held, Held::Unreported);
    (equalizer.slot_count > 1).then_some(view)
}
