use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Control;
use super::Earbuds;
use crate::gesture::Side;
use crate::heard::Outcome;
use crate::model::Features;
use crate::picks;
use crate::picks::Unnamed;
use crate::request::NoiseMode;

const NOT_WORN: &str = "Put the earbuds in first";

impl Earbuds {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let battery = self.battery.unwrap_or_default().shown();
        let features = &self.features;
        let refused = self.refused;
        json!({
            "link": self.link.word(),
            "noun": features.noun,
            "battery": battery.levels(),
            "charging": battery.charging(),
            "noise": self.noise_view(features),
            "menus": self.menus(features),
            "switches": self.switches_view(),
            "about": self.about.lines(),
            "refused": refused.map(|(control, outcome)| refusal(control, outcome)),
        })
    }

    fn noise_view(&self, features: &Features) -> Option<Value> {
        features.noise?;
        let held = self.held.noise?;
        let modes = NoiseMode::ALL.map(|mode| Choice::new(mode.code(), mode.key(), mode.name()));
        let view = choices::table_view(&modes, |_| true, Some(held.mode), Held::Unnamed);
        Some(view)
    }

    fn menus(&self, features: &Features) -> Value {
        let mut menus = Map::new();
        self.add_noise_levels(features, &mut menus);
        self.add_presets(features, &mut menus);
        self.add_gestures(features, &mut menus);
        Value::Object(menus)
    }

    fn add_noise_levels(&self, features: &Features, menus: &mut Map<String, Value>) {
        let (Some(noise), Some(held)) = (features.noise, self.held.noise) else {
            return;
        };
        let levels = [
            (
                Control::AncLevel,
                "Noise canceling level",
                noise.anc_levels,
                held.anc_level,
            ),
            (
                Control::AwarenessLevel,
                "Awareness",
                noise.awareness_levels,
                held.awareness_level,
            ),
        ];
        for (control, name, levels, level) in levels {
            if levels.is_empty() {
                continue;
            }
            let word = control.word();
            let part = picks::part(word, "", &picks::every(levels), level);
            menus.insert(word.to_string(), menu(name, &[part]));
        }
    }

    fn add_presets(&self, features: &Features, menus: &mut Map<String, Value>) {
        let (Some(names), Some(held)) = (features.presets, &self.held.equalizer) else {
            return;
        };
        let offered = picks::offered(names, &held.offered, Unnamed::NumberedPresets);
        if offered.is_empty() {
            return;
        }
        let word = Control::Equalizer.word();
        let part = picks::part(word, "", &offered, held.preset);
        menus.insert(word.to_string(), menu("Equalizer", &[part]));
    }

    fn add_gestures(&self, features: &Features, menus: &mut Map<String, Value>) {
        for (gesture, sides) in features.gestures {
            let Some(held) = self.held.gesture(*gesture) else {
                continue;
            };
            let offered = picks::offered(gesture.actions(), &held.offered, Unnamed::LeftOut);
            if offered.is_empty() {
                continue;
            }
            let parts = sides.each().iter().map(|side| {
                let control = Control::Gesture(*gesture, *side);
                let code = if *side == Side::Right {
                    held.right
                } else {
                    held.left
                };
                picks::part(control.word(), sides.heading(*side), &offered, code)
            });
            menus.insert(
                gesture.key().to_string(),
                menu(gesture.name(), &parts.collect::<Vec<_>>()),
            );
        }
    }

    fn switches_view(&self) -> Value {
        let switches = self.held.switches.iter();
        let reported: Map<String, Value> = switches
            .map(|(switch, on)| (switch.word().to_string(), Value::Bool(*on)))
            .collect();
        Value::Object(reported)
    }
}

fn refusal(control: Control, outcome: Outcome) -> Value {
    match outcome {
        Outcome::NotWorn => json!({"control": control.word(), "message": NOT_WORN}),
        Outcome::Done | Outcome::Refused => json!({"control": control.word()}),
    }
}

fn menu(name: &str, parts: &[Value]) -> Value {
    json!({"name": name, "parts": parts})
}
