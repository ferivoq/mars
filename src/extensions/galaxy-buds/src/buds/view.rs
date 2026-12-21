use std::iter;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Buds;
use super::CYCLE_MODES_AT_LEAST;
use crate::about::Answer;
use crate::about::Detail;
use crate::choices;
use crate::choices::EqPreset;
use crate::choices::NoiseMode;
use crate::model::TouchHold;
use crate::settings::Settings;
use crate::settings::Side;
use crate::switch::Switch;

type Reported = fn(&Settings) -> Option<u8>;

impl Buds {
    #[must_use]
    pub(crate) fn view(&self) -> Value {
        let features = self.model.features();
        let settings = self.settings().ok();
        let about = features.filter(|has| has.about);
        let noise_cycle = features.filter(|has| has.noise_cycle);
        let equalizer = features.filter(|has| !has.eq_presets.is_empty());
        let touch_hold = features.and_then(|has| has.touch_hold);
        json!({
            "link": self.link.word(),
            "battery": {
                "left": self.battery.left,
                "right": self.battery.right,
                "case": self.battery.case,
            },
            "charging": {
                "left": self.charging.left,
                "right": self.charging.right,
                "case": self.charging.case,
            },
            "noise": features.map(|has| noise_view(has.noise_modes, settings)),
            "noise_cycle": noise_cycle
                .and_then(|has| noise_cycle_view(has.noise_modes, settings)),
            "ambient_level": features.and_then(|has| {
                level_view(has.ambient_level_max, settings, |heard| heard.ambient_level)
            }),
            "anc_level": features
                .and_then(|has| level_view(has.anc_level_max, settings, |heard| heard.anc_level)),
            "balance": features
                .and_then(|has| level_view(has.balance_max, settings, |heard| heard.balance)),
            "eq": equalizer.map(|has| equalizer_view(has.eq_presets, settings)),
            "touch_hold": touch_hold.map(|hold| touch_hold_view(&hold, settings)),
            "switches": features.map(|has| switches_view(has.switches, settings)),
            "about": about.map(|_| about_view(&self.about)),
            "ringing": self.ringing,
        })
    }
}

fn noise_view(modes: &[NoiseMode], settings: Option<&Settings>) -> Value {
    let held = settings.map(|heard| heard.noise);
    json!({
        "mode": held.map(choices::key_of),
        "modes": choices::listed(modes, held),
    })
}

fn noise_cycle_view(modes: &[NoiseMode], settings: Option<&Settings>) -> Option<Value> {
    let held = match settings {
        Some(heard) => Some(heard.noise_cycle?),
        None => None,
    };
    let cycled = |side: Side| {
        let mask = held?.on(side);
        let modes = modes.iter().copied();
        let in_cycle: Vec<NoiseMode> = modes.filter(|mode| mask & mode.cycle_bit() != 0).collect();
        Some(choices::keys(&in_cycle))
    };
    Some(json!({
        "left": cycled(Side::Left),
        "right": cycled(Side::Right),
        "modes": choices::listed(modes, iter::empty()),
        "at_least": CYCLE_MODES_AT_LEAST,
    }))
}

fn level_view(max: Option<u8>, settings: Option<&Settings>, reported: Reported) -> Option<Value> {
    let max = max?;
    let held = match settings {
        Some(heard) => Some(reported(heard)?),
        None => None,
    };
    Some(json!({
        "value": held.filter(|level| *level <= max),
        "max": max,
    }))
}

fn equalizer_view(presets: &[EqPreset], settings: Option<&Settings>) -> Value {
    let held = settings.map(|heard| heard.equalizer);
    json!({
        "preset": held.map(choices::key_of),
        "presets": choices::listed(presets, held),
    })
}

fn touch_hold_view(hold: &TouchHold, settings: Option<&Settings>) -> Value {
    let held = settings.map(|heard| heard.touch_hold);
    let left = held.map(|actions| hold.action_of(actions.left));
    let right = held.map(|actions| hold.action_of(actions.right));
    let offered = hold.actions();
    json!({
        "left": left.map(choices::key_of),
        "right": right.map(choices::key_of),
        "options": {
            "left": choices::listed(&offered, left),
            "right": choices::listed(&offered, right),
        },
    })
}

fn switches_view(switches: &[Switch], settings: Option<&Settings>) -> Value {
    let reported: Map<String, Value> = switches
        .iter()
        .filter_map(|switch| {
            let on = settings?.switch(*switch)?;
            Some((switch.word().to_string(), Value::Bool(on)))
        })
        .collect();
    Value::Object(reported)
}

fn about_view(answers: &[Answer]) -> Vec<Value> {
    let mut lines = Vec::new();
    for detail in Detail::ALL {
        let Some(answer) = answers.iter().find(|answer| answer.detail == *detail) else {
            continue;
        };
        let (key, name) = (detail.key(), detail.name());
        match (answer.left.as_deref(), answer.right.as_deref()) {
            (Some(left), Some(right)) if left != right => {
                lines.push(about_line(
                    &format!("{key}_left"),
                    &format!("{name} (left)"),
                    left,
                ));
                lines.push(about_line(
                    &format!("{key}_right"),
                    &format!("{name} (right)"),
                    right,
                ));
            }
            (Some(both), _) | (None, Some(both)) => lines.push(about_line(key, name, both)),
            (None, None) => {}
        }
    }
    lines
}

fn about_line(key: &str, name: &str, value: &str) -> Value {
    json!({"key": key, "name": name, "value": value})
}
