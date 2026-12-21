use serde_json::Value;

use super::Buds;
use super::CYCLE_MODES_AT_LEAST;
use super::Control;
use super::Refused;
use crate::choices;
use crate::choices::EqPreset;
use crate::choices::HoldAction;
use crate::choices::NoiseMode;
use crate::message::Request;
use crate::model::Features;
use crate::settings::Setting;
use crate::settings::Settings;
use crate::settings::Side;
use crate::switch::Switch;

impl Buds {
    pub(crate) fn ring_request(&self, on: bool) -> Result<Request, Refused> {
        self.settings()?;
        Ok(if on {
            Request::RingStart
        } else {
            Request::RingStop
        })
    }

    pub(crate) fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        let settings = self.settings()?;
        let features = self.model.features().ok_or(Refused::UnsupportedModel)?;
        let setting = match control {
            Control::Noise => noise_setting(&features, value)?,
            Control::NoiseCycle(side) => noise_cycle_setting(&features, settings, side, value)?,
            Control::AmbientLevel => {
                let max = features.ambient_level_max;
                Setting::AmbientLevel(level(control, max, settings.ambient_level, value)?)
            }
            Control::AncLevel => {
                let max = features.anc_level_max;
                Setting::AncLevel(level(control, max, settings.anc_level, value)?)
            }
            Control::Balance => {
                let max = features.balance_max;
                Setting::Balance(level(control, max, settings.balance, value)?)
            }
            Control::Equalizer => equalizer_setting(&features, value)?,
            Control::TouchHold(side) => touch_hold_setting(&features, settings, side, value)?,
            Control::Switch(switch) => switch_setting(&features, settings, switch, value)?,
        };
        Ok(Request::Set(setting))
    }
}

fn noise_setting(features: &Features, value: &Value) -> Result<Setting, Refused> {
    let modes = features.noise_modes;
    let mode = value.as_str().and_then(NoiseMode::from_key);
    mode.filter(|mode| modes.contains(mode))
        .map(Setting::Noise)
        .ok_or_else(|| bad_value(Control::Noise, one_of(&choices::keys(modes))))
}

fn noise_cycle_setting(
    features: &Features,
    settings: &Settings,
    side: Side,
    value: &Value,
) -> Result<Setting, Refused> {
    let control = Control::NoiseCycle(side);
    if !features.noise_cycle {
        return Err(Refused::NotOnThisModel(control.word()));
    }
    let held = settings.noise_cycle;
    let held = held.ok_or_else(|| Refused::NotReported(control.word()))?;
    let modes = features.noise_modes;
    let mask = value.as_array().and_then(|keys| cycle_mask(modes, keys));
    let mask = mask
        .filter(|mask| mask.count_ones() >= CYCLE_MODES_AT_LEAST)
        .ok_or_else(|| {
            let keys = choices::keys(modes).join(", ");
            bad_value(control, format!("{CYCLE_MODES_AT_LEAST} or more of {keys}"))
        })?;
    Ok(Setting::NoiseCycle(held.with(side, mask)))
}

fn cycle_mask(modes: &[NoiseMode], keys: &[Value]) -> Option<u8> {
    let mut mask = 0;
    for key in keys {
        let mode = key.as_str().and_then(NoiseMode::from_key)?;
        if !modes.contains(&mode) {
            return None;
        }
        mask |= mode.cycle_bit();
    }
    Some(mask)
}

fn level(
    control: Control,
    max: Option<u8>,
    reported: Option<u8>,
    value: &Value,
) -> Result<u8, Refused> {
    let max = max.ok_or_else(|| Refused::NotOnThisModel(control.word()))?;
    reported.ok_or_else(|| Refused::NotReported(control.word()))?;
    let level = value.as_u64().and_then(|level| u8::try_from(level).ok());
    level
        .filter(|level| *level <= max)
        .ok_or_else(|| bad_value(control, format!("a level from 0 to {max}")))
}

fn equalizer_setting(features: &Features, value: &Value) -> Result<Setting, Refused> {
    let presets = features.eq_presets;
    if presets.is_empty() {
        return Err(Refused::NotOnThisModel(Control::Equalizer.word()));
    }
    let preset = value.as_str().and_then(EqPreset::from_key);
    preset
        .filter(|preset| presets.contains(preset))
        .map(Setting::Equalizer)
        .ok_or_else(|| bad_value(Control::Equalizer, one_of(&choices::keys(presets))))
}

fn touch_hold_setting(
    features: &Features,
    settings: &Settings,
    side: Side,
    value: &Value,
) -> Result<Setting, Refused> {
    let control = Control::TouchHold(side);
    let hold = features.touch_hold;
    let hold = hold.ok_or_else(|| Refused::NotOnThisModel(control.word()))?;
    let action = value.as_str().and_then(HoldAction::from_key);
    let actions = action.and_then(|action| hold.with_action(settings.touch_hold, side, action));
    let actions = actions.ok_or_else(|| {
        let offered = choices::keys(&hold.actions());
        bad_value(control, one_of(&offered))
    })?;
    Ok(Setting::TouchHold {
        actions,
        assistants: hold.assistants(),
    })
}

fn switch_setting(
    features: &Features,
    settings: &Settings,
    switch: Switch,
    value: &Value,
) -> Result<Setting, Refused> {
    let control = Control::Switch(switch);
    if !features.switches.contains(&switch) {
        return Err(Refused::NotOnThisModel(control.word()));
    }
    let on = value.as_bool();
    let on = on.ok_or_else(|| bad_value(control, "true or false".into()))?;
    let setting = settings.switched(switch, on);
    setting.ok_or_else(|| Refused::NotReported(control.word()))
}

fn bad_value(control: Control, takes: String) -> Refused {
    Refused::BadValue {
        control: control.word(),
        takes,
    }
}

fn one_of(keys: &[&str]) -> String {
    format!("one of {}", keys.join(", "))
}
