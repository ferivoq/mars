use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use serde_json::Value;

use super::Control;
use super::Soundcore;
use crate::equalizer;
use crate::equalizer::Preset;
use crate::message::Request;
use crate::model::Features;
use crate::modes::AMBIENT;
use crate::modes::AMBIENT_TRANSPARENCY;
use crate::modes::SCENES;
use crate::modes::SoundModes;
use crate::state_layout::Settings;
use crate::switch::Flag;
use crate::switch::ModeSwitch;
use crate::switch::Switch;

const NOT_CANCELLING: &str = "noise cancellation is off";
const ANOTHER_KIND: &str = "noise cancellation is neither manual nor adaptive";
const ADAPTIVE: &str = "noise cancellation is adaptive";
const NOT_TRANSPARENT: &str = "transparency is off";
const NEITHER_ON: &str = "noise cancellation and transparency are off";

impl Soundcore {
    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        let features = match (self.link, self.features) {
            (Link::Ready, Some(features)) => features,
            (Link::Unsupported, _) => return Err(Refused::UnsupportedModel),
            (_, Some(_) | None) => return Err(Refused::NotReady),
        };
        if !has(&features, control) {
            return Err(Refused::NotOnThisModel(control.word()));
        }
        let settings = self.settings.as_ref();
        let settings = settings.ok_or_else(|| Refused::NotReported(control.word()))?;
        match control {
            Control::Noise => noise(settings.modes, value),
            Control::AncScene => scene(settings.modes, value),
            Control::AncLevel => strength(&features, settings.modes, value),
            Control::Equalizer => preset(value),
            Control::Switch(Switch::Flag(flag)) => flagged(settings, flag, value),
            Control::Switch(Switch::Mode(switch)) => switched(settings.modes, switch, value),
        }
    }
}

fn has(features: &Features, control: Control) -> bool {
    match control {
        Control::Noise => features.modes.is_some(),
        Control::AncScene => features.modes.is_some() && features.manual_strengths == 0,
        Control::AncLevel => features.manual_strengths > 0,
        Control::Equalizer => features.equalizer,
        Control::Switch(switch) => features.switches.contains(&switch),
    }
}

fn noise(modes: SoundModes, value: &Value) -> Result<Request, Refused> {
    let ambient = value
        .as_str()
        .and_then(|key| choices::by_key(AMBIENT, key))
        .ok_or_else(|| Refused::not_one_of(Control::Noise.word(), keys_of(AMBIENT)))?;
    Ok(Request::SetSoundModes(modes.with_ambient(ambient.wire)))
}

fn scene(modes: SoundModes, value: &Value) -> Result<Request, Refused> {
    let control = Control::AncScene;
    modes.scene().ok_or(Refused::NotWhile(NOT_CANCELLING))?;
    let scene = value
        .as_str()
        .and_then(|key| choices::by_key(SCENES, key))
        .ok_or_else(|| Refused::not_one_of(control.word(), keys_of(SCENES)))?;
    Ok(Request::SetSoundModes(modes.with_scene(scene.wire)))
}

fn strength(features: &Features, modes: SoundModes, value: &Value) -> Result<Request, Refused> {
    let control = Control::AncLevel;
    if modes.adaptive().ok_or_else(|| without_cancelling(modes))? {
        return Err(Refused::NotWhile(ADAPTIVE));
    }
    let highest = features.manual_strengths - 1;
    let level = value.as_u64().and_then(|level| u8::try_from(level).ok());
    let level = level
        .filter(|level| *level <= highest)
        .ok_or_else(|| bad_value(control, format!("a level from 0 to {highest}")))?;
    Ok(Request::SetSoundModes(
        modes.with_manual_strength(level + 1),
    ))
}

fn preset(value: &Value) -> Result<Request, Refused> {
    let preset = value.as_str().and_then(Preset::by_key);
    preset
        .map(Request::SetEqualizer)
        .ok_or_else(|| Refused::not_one_of(Control::Equalizer.word(), equalizer::keys()))
}

fn flagged(settings: &Settings, flag: Flag, value: &Value) -> Result<Request, Refused> {
    let control = Control::Switch(Switch::Flag(flag));
    settings
        .flag(flag)
        .ok_or_else(|| Refused::NotReported(control.word()))?;
    Ok(Request::SetFlag(flag, on_or_off(control, value)?))
}

fn switched(modes: SoundModes, switch: ModeSwitch, value: &Value) -> Result<Request, Refused> {
    let control = Control::Switch(Switch::Mode(switch));
    let on = on_or_off(control, value)?;
    let (held, asked) = match switch {
        ModeSwitch::AdaptiveAnc => (modes.adaptive(), modes.with_adaptive(on)),
        ModeSwitch::VocalMode => (modes.vocal(), modes.with_vocal(on)),
        ModeSwitch::WindNoise => (modes.wind_reduction(), modes.with_wind_reduction(on)),
    };
    held.ok_or_else(|| out_of_reach(modes, switch))?;
    Ok(Request::SetSoundModes(asked))
}

fn out_of_reach(modes: SoundModes, switch: ModeSwitch) -> Refused {
    match switch {
        ModeSwitch::AdaptiveAnc => without_cancelling(modes),
        ModeSwitch::VocalMode if modes.ambient() == AMBIENT_TRANSPARENCY => {
            Refused::NotReported(Switch::Mode(switch).word())
        }
        ModeSwitch::VocalMode => Refused::NotWhile(NOT_TRANSPARENT),
        ModeSwitch::WindNoise => Refused::NotWhile(NEITHER_ON),
    }
}

fn without_cancelling(modes: SoundModes) -> Refused {
    Refused::NotWhile(if modes.cancels_noise() {
        ANOTHER_KIND
    } else {
        NOT_CANCELLING
    })
}

fn on_or_off(control: Control, value: &Value) -> Result<bool, Refused> {
    let on = value.as_bool();
    on.ok_or_else(|| bad_value(control, "true or false".into()))
}

fn bad_value(control: Control, takes: String) -> Refused {
    Refused::BadValue {
        control: control.word(),
        takes,
    }
}

fn keys_of(offered: &[Choice<u8>]) -> impl Iterator<Item = &'static str> {
    offered.iter().map(|choice| choice.key)
}
