use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Taken;
use serde_json::Value;

use super::Bass;
use super::Control;
use super::Earphones;
use crate::message::BassStep;
use crate::message::Numbered;
use crate::message::Request;
use crate::message::Setting;
use crate::message::Side;
use crate::model::RingForm;
use crate::noise::Kind;
use crate::noise::NoiseMode;
use crate::noise::Strength;

fn switched(control: Control, value: &Value) -> Result<bool, Refused> {
    value.as_bool().ok_or_else(|| Refused::BadValue {
        control: control.word(),
        takes: "true or false".into(),
    })
}

fn once_reported<T>(held: Option<T>, control: Control) -> Result<T, Refused> {
    held.ok_or(Refused::NotReported(control.word()))
}

impl Earphones {
    fn ready(&self) -> Result<(), Refused> {
        match self.link {
            Link::Ready => Ok(()),
            Link::Unsupported => Err(Refused::UnsupportedModel),
            Link::Trying { .. }
            | Link::Waiting { .. }
            | Link::Disconnected
            | Link::NeedsSetup
            | Link::Failed => Err(Refused::NotReady),
        }
    }

    fn strength_for_cancelling(&self, offered: &[Strength]) -> Strength {
        let last = self.reported.last_strength;
        let last_offered = last.filter(|strength| offered.contains(strength));
        last_offered.unwrap_or(Strength::High)
    }

    pub(super) fn set_taken(
        &mut self,
        control: Control,
        value: &Value,
    ) -> Result<Taken<Numbered>, Refused> {
        let request = match self.request_to_set(control, value) {
            Err(Refused::BadValue { .. }) if self.holds_already(control, value) => {
                self.reported.sets.let_go(control);
                return Ok(Taken::Held);
            }
            request => request?,
        };
        if self.reported.sets.takes_a_set() {
            return Ok(Taken::Write(self.reported.sets.next(request)));
        }
        self.reported.sets.hold(control, request);
        Ok(Taken::Held)
    }

    fn holds_already(&self, control: Control, value: &Value) -> bool {
        let key = value.as_str();
        match control {
            Control::Equalizer => {
                let held = self.reported.preset.map(|preset| preset.key_and_name().0);
                key.is_some() && held == key
            }
            Control::AncStrength => match self.reported.noise {
                Some(NoiseMode::Cancelling(strength)) => key == Some(strength.key()),
                Some(NoiseMode::Transparency | NoiseMode::Off) | None => false,
            },
            Control::Noise
            | Control::LowLatency
            | Control::InEar
            | Control::Bass
            | Control::BassLevel
            | Control::Ring(_) => false,
        }
    }

    pub(super) fn whole_ring(&self, on: bool) -> Result<Numbered, Refused> {
        let request = self.request_to_ring(None, on)?;
        if !self.reported.sets.takes_a_set() {
            return Err(Refused::NotReady);
        }
        Ok(self.reported.sets.next(request))
    }

    fn bass_being_set(&self) -> Option<Bass> {
        let mut newest_first = self.reported.sets.newest_first();
        newest_first.find_map(|request| match request {
            Request::Set(Setting::Bass { on, step }) => Some(Bass {
                on,
                level: step.wire(),
            }),
            Request::Ask(_) | Request::Set(_) | Request::Ring { .. } => None,
        })
    }

    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        self.ready()?;
        if let Control::Ring(side) = control {
            return self.request_to_ring(Some(side), switched(control, value)?);
        }
        self.setting(control, value).map(Request::Set)
    }

    pub(super) fn request_to_ring(&self, side: Option<Side>, on: bool) -> Result<Request, Refused> {
        self.ready()?;
        let form = match side {
            None => RingForm::Whole,
            Some(_) => RingForm::EachSide,
        };
        if self.has().ring != Some(form) {
            let word = side.map_or("ring", |side| Control::Ring(side).word());
            return Err(Refused::NotOnThisModel(word));
        }
        Ok(Request::Ring { side, on })
    }

    fn setting(&self, control: Control, value: &Value) -> Result<Setting, Refused> {
        let has = self.has();
        let lacking = Refused::NotOnThisModel(control.word());
        match control {
            Control::Noise | Control::AncStrength => self.noise_setting(control, value),
            Control::LowLatency if has.low_latency => {
                once_reported(self.reported.low_latency, control)?;
                Ok(Setting::LowLatency(switched(control, value)?))
            }
            Control::InEar if has.in_ear => {
                once_reported(self.reported.in_ear, control)?;
                Ok(Setting::InEar(switched(control, value)?))
            }
            Control::Bass | Control::BassLevel if has.bass => self.bass_setting(control, value),
            Control::Equalizer if !has.presets.is_empty() => {
                once_reported(self.reported.preset, control)?;
                let key = value.as_str().unwrap_or_default();
                let preset = has.presets.iter().find(|preset| preset.key() == key);
                let preset = preset.ok_or_else(|| {
                    let keys = has.presets.iter().map(|preset| preset.key());
                    Refused::not_one_of(control.word(), keys)
                })?;
                Ok(Setting::Preset(*preset))
            }
            Control::LowLatency
            | Control::InEar
            | Control::Bass
            | Control::BassLevel
            | Control::Equalizer
            | Control::Ring(_) => Err(lacking),
        }
    }

    fn noise_setting(&self, control: Control, value: &Value) -> Result<Setting, Refused> {
        let offered = self.has().noise;
        let offered = offered.ok_or(Refused::NotOnThisModel(control.word()))?;
        once_reported(self.reported.noise, control)?;
        let key = value.as_str().unwrap_or_default();
        let mode = if control == Control::AncStrength {
            let strength = Strength::of_key(key).filter(|strength| offered.contains(strength));
            strength.map(NoiseMode::Cancelling).ok_or_else(|| {
                if offered.is_empty() {
                    Refused::NotOnThisModel(control.word())
                } else {
                    let keys = offered.iter().map(|strength| strength.key());
                    Refused::not_one_of(control.word(), keys)
                }
            })?
        } else {
            let kinds = Kind::ALL.map(Kind::key);
            let kind = Kind::of_key(key);
            let kind = kind.ok_or_else(|| Refused::not_one_of(control.word(), kinds))?;
            match kind {
                Kind::Cancelling => NoiseMode::Cancelling(self.strength_for_cancelling(offered)),
                Kind::Transparency => NoiseMode::Transparency,
                Kind::Off => NoiseMode::Off,
            }
        };
        Ok(Setting::Noise(mode))
    }

    fn bass_setting(&self, control: Control, value: &Value) -> Result<Setting, Refused> {
        let reported = once_reported(self.reported.bass, control)?;
        let held = self.bass_being_set().unwrap_or(reported);
        if control == Control::Bass {
            let step = BassStep::of_wire(held.level);
            let step = step.ok_or(Refused::NotReported(Control::BassLevel.word()))?;
            let on = switched(control, value)?;
            return Ok(Setting::Bass { on, step });
        }
        let step = value.as_u64().and_then(BassStep::of_index);
        let step = step.ok_or_else(|| Refused::BadValue {
            control: control.word(),
            takes: format!("a whole number from 0 to {}", BassStep::LAST),
        })?;
        Ok(Setting::Bass { on: held.on, step })
    }
}
