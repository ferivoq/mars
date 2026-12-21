use mars_ext_accessory::Cell;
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
use crate::choices::Worded;
use crate::message::Battery;
use crate::message::Charging;
use crate::model::TouchHold;
use crate::settings::Settings;
use crate::settings::Side;
use crate::switch::Switch;

type Reported = fn(&Settings) -> Option<u8>;

impl Buds {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let features = self.model.features();
        let settings = self.settings().ok();
        let about = features.filter(|has| has.about);
        let noise_cycle = features.filter(|has| has.noise_cycle);
        let equalizer = features.filter(|has| !has.eq_presets.is_empty());
        let touch_hold = features.and_then(|has| has.touch_hold);
        let battery = battery_shown(self.battery, self.charging);
        json!({
            "link": self.link.word(),
            "battery": battery.levels(),
            "charging": battery.charging(),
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

fn battery_shown(battery: Battery, charging: Charging) -> mars_ext_accessory::Battery {
    let cell = |level: Option<u8>, charging: bool| level.map(|level| Cell { level, charging });
    mars_ext_accessory::Battery {
        single: None,
        left: cell(battery.left, charging.left),
        right: cell(battery.right, charging.right),
        case: cell(battery.case, charging.case),
    }
}

fn noise_view(modes: &[NoiseMode], settings: Option<&Settings>) -> Value {
    choices::view(modes, settings.map(|heard| heard.noise))
}

fn noise_cycle_view(modes: &[NoiseMode], settings: Option<&Settings>) -> Option<Value> {
    let held = match settings {
        Some(heard) => Some(heard.noise_cycle?),
        None => None,
    };
    let cycled = |side: Side| {
        let mask = held?.on(side);
        let modes = modes.iter().copied();
        let in_cycle = modes.filter(|mode| mask & mode.cycle_bit() != 0);
        Some(in_cycle.map(NoiseMode::key).collect::<Vec<_>>())
    };
    Some(json!({
        "left": cycled(Side::Left),
        "right": cycled(Side::Right),
        "modes": choices::options(modes),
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
    choices::view(presets, settings.map(|heard| heard.equalizer))
}

fn touch_hold_view(hold: &TouchHold, settings: Option<&Settings>) -> Value {
    let held = settings.map(|heard| heard.touch_hold);
    let left = held.map(|actions| hold.action_of(actions.left));
    let right = held.map(|actions| hold.action_of(actions.right));
    let offered = hold.actions();
    json!({
        "left": choices::view(&offered, left),
        "right": choices::view(&offered, right),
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
