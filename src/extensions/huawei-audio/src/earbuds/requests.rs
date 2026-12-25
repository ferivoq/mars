use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use serde_json::Value;

use super::Control;
use super::Earbuds;
use crate::gesture::Gesture;
use crate::gesture::Side;
use crate::model::Features;
use crate::picks;
use crate::picks::Pick;
use crate::picks::Unnamed;
use crate::request::NoiseMode;
use crate::request::Request;
use crate::request::Setting;
use crate::switch::Switch;

#[must_use]
pub(super) fn control_of(setting: Setting) -> Control {
    match setting {
        Setting::Noise {
            mode: NoiseMode::Anc,
            level: Some(_),
        } => Control::AncLevel,
        Setting::Noise {
            mode: NoiseMode::Awareness,
            level: Some(_),
        } => Control::AwarenessLevel,
        Setting::Noise { .. } => Control::Noise,
        Setting::Equalizer(_) => Control::Equalizer,
        Setting::Gesture { gesture, side, .. } => Control::Gesture(gesture, side),
        Setting::Switch(switch, _) => Control::Switch(switch),
    }
}

impl Earbuds {
    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        let features = match self.link {
            Link::Ready if !self.asking.is_quiet() => self.features,
            Link::Unsupported => return Err(Refused::UnsupportedModel),
            _ => return Err(Refused::NotReady),
        };
        let setting = match control {
            Control::Noise => self.noise_mode(&features, value)?,
            Control::AncLevel | Control::AwarenessLevel => {
                self.noise_level(&features, control, value)?
            }
            Control::Equalizer => self.preset(&features, value)?,
            Control::Gesture(gesture, side) => self.gesture(&features, gesture, side, value)?,
            Control::Switch(switch) => self.switch(&features, switch, value)?,
        };
        Ok(Request::Set(setting))
    }

    fn noise_mode(&self, features: &Features, value: &Value) -> Result<Setting, Refused> {
        let word = Control::Noise.word();
        features.noise.ok_or(Refused::NotOnThisModel(word))?;
        self.held.noise.ok_or(Refused::NotReported(word))?;
        let mut modes = NoiseMode::ALL.into_iter();
        let mode = value
            .as_str()
            .and_then(|key| modes.find(|mode| mode.key() == key));
        let keys = NoiseMode::ALL.map(NoiseMode::key);
        let mode = mode.ok_or_else(|| Refused::not_one_of(word, keys))?;
        Ok(Setting::Noise { mode, level: None })
    }

    fn noise_level(
        &self,
        features: &Features,
        control: Control,
        value: &Value,
    ) -> Result<Setting, Refused> {
        let word = control.word();
        let noise = features.noise.ok_or(Refused::NotOnThisModel(word))?;
        let (mode, levels) = if control == Control::AncLevel {
            (NoiseMode::Anc, noise.anc_levels)
        } else {
            (NoiseMode::Awareness, noise.awareness_levels)
        };
        if levels.is_empty() {
            return Err(Refused::NotOnThisModel(word));
        }
        self.held.noise.ok_or(Refused::NotReported(word))?;
        let level = code_in(control, value, &picks::every(levels))?;
        Ok(Setting::Noise {
            mode,
            level: Some(level),
        })
    }

    fn preset(&self, features: &Features, value: &Value) -> Result<Setting, Refused> {
        let word = Control::Equalizer.word();
        let names = features.presets.ok_or(Refused::NotOnThisModel(word))?;
        let held = self.held.equalizer.as_ref();
        let held = held.ok_or(Refused::NotReported(word))?;
        let offered = picks::offered(names, &held.offered, Unnamed::NumberedPresets);
        code_in(Control::Equalizer, value, &offered).map(Setting::Equalizer)
    }

    fn gesture(
        &self,
        features: &Features,
        gesture: Gesture,
        side: Side,
        value: &Value,
    ) -> Result<Setting, Refused> {
        let control = Control::Gesture(gesture, side);
        let word = control.word();
        let sides = features.sides_of(gesture);
        let has_the_side = sides.is_some_and(|sides| sides.each().contains(&side));
        if !has_the_side {
            return Err(Refused::NotOnThisModel(word));
        }
        let held = self.held.gesture(gesture);
        let held = held.ok_or(Refused::NotReported(word))?;
        let offered = picks::offered(gesture.actions(), &held.offered, Unnamed::LeftOut);
        let code = code_in(control, value, &offered)?;
        Ok(Setting::Gesture {
            gesture,
            side,
            code,
        })
    }

    fn switch(
        &self,
        features: &Features,
        switch: Switch,
        value: &Value,
    ) -> Result<Setting, Refused> {
        let word = switch.word();
        if !features.switches.contains(&switch) {
            return Err(Refused::NotOnThisModel(word));
        }
        self.held.switch(switch).ok_or(Refused::NotReported(word))?;
        let on = value.as_bool().ok_or_else(|| Refused::BadValue {
            control: word,
            takes: "true or false".to_string(),
        })?;
        Ok(Setting::Switch(switch, on))
    }
}

fn code_in(control: Control, value: &Value, offered: &[Pick]) -> Result<u8, Refused> {
    let code = value.as_str().and_then(|key| picks::code_of(offered, key));
    let keys = offered.iter().map(|pick| pick.key.as_str());
    code.ok_or_else(|| Refused::not_one_of(control.word(), keys))
}
