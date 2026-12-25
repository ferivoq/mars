use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Taken;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::by_key;
use serde_json::Value;

use super::Control;
use super::Headphones;
use crate::choices;
use crate::functions::Feature;
use crate::heard::AMBIENT_LEVEL_AT_MOST;
use crate::noise::NoiseMode;
use crate::readings::Eq;
use crate::readings::Named;
use crate::request::Change;
use crate::request::Command;
use crate::request::Generation;
use crate::request::Query;
use crate::request::Request;

pub(super) const VOLUME_STEPS_EACH_WAY: i8 = 2;
const VOLUME_STEP_LAST: u8 = 4;
const EQ_VALUE_COUNTS: [usize; 2] = [6, 10];
const EQ_STEPS_AT_LEAST: u8 = 3;

fn bad_value(control: Control, takes: impl Into<String>) -> Refused {
    Refused::BadValue {
        control: control.word(),
        takes: takes.into(),
    }
}

fn on_off(control: Control, value: &Value) -> Result<bool, Refused> {
    let on = value.as_bool();
    on.ok_or_else(|| bad_value(control, "true or false"))
}

fn step(control: Control, value: &Value, last: u8) -> Result<u8, Refused> {
    let step = value.as_u64().and_then(|step| u8::try_from(step).ok());
    let within = step.filter(|step| *step <= last);
    within.ok_or_else(|| bad_value(control, format!("a whole number from 0 to {last}")))
}

fn picked(control: Control, offered: &[Choice<u8>], value: &Value) -> Result<u8, Refused> {
    let key = value.as_str();
    let choice = key.and_then(|key| by_key(offered, key));
    let wire = choice.map(|choice| choice.wire);
    wire.ok_or_else(|| Refused::not_one_of(control.word(), offered.iter().map(|choice| choice.key)))
}

impl Headphones {
    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        let (generation, change) = self.change_to_set(control, value)?;
        Ok(self.set_of(generation, change))
    }

    pub(super) fn set_taken(
        &mut self,
        control: Control,
        value: &Value,
    ) -> Result<Taken<Request>, Refused> {
        let (generation, change) = self.change_to_set(control, value)?;
        if self.wire.takes_a_set() {
            return Ok(Taken::Write(self.set_of(generation, change)));
        }
        self.wire.hold(change);
        Ok(Taken::Held)
    }

    fn set_of(&self, generation: Generation, change: Change) -> Request {
        Request::Command {
            seq: self.wire.seq(),
            generation,
            command: Command::Set(change),
        }
    }

    fn change_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<(Generation, Change), Refused> {
        let generation = match (self.link, self.generation) {
            (Link::Unsupported, _) => return Err(Refused::UnsupportedModel),
            (Link::Ready, Some(generation)) if !self.wire.gave_up() => generation,
            _ => return Err(Refused::NotReady),
        };
        let change = self.change(generation, control, value)?;
        Ok((generation, change))
    }

    fn reported<T>(
        &self,
        feature: Feature,
        control: Control,
        held: Option<T>,
    ) -> Result<T, Refused> {
        if !self.has(feature) {
            return Err(Refused::NotOnThisModel(control.word()));
        }
        held.ok_or(Refused::NotReported(control.word()))
    }

    fn change(
        &self,
        generation: Generation,
        control: Control,
        value: &Value,
    ) -> Result<Change, Refused> {
        let held = &self.readings;
        match control {
            Control::Noise | Control::AmbientLevel | Control::FocusOnVoice => {
                self.noise_change(generation, control, value)
            }
            Control::Eq | Control::EqBand(_) => self.eq_change(generation, control, value),
            Control::Upscaling => {
                self.reported(Feature::Upscaling, control, held.upscaling)?;
                Ok(Change::Upscaling(generation, on_off(control, value)?))
            }
            Control::AutoPowerOff => {
                self.reported(Feature::AutoPowerOff, control, held.auto_power_off)?;
                let offered = self.auto_power_off_offered();
                let code = picked(control, &offered, value)?;
                Ok(Change::AutoPowerOff(generation, code))
            }
            Control::Switch(named) => self.switch_change(generation, named, control, value),
            Control::VoiceGuidance => {
                self.reported(Feature::VoiceGuidance, control, held.voice_guidance)?;
                Ok(Change::VoiceGuidance(generation, on_off(control, value)?))
            }
            Control::VoiceGuidanceVolume => {
                let volume = held.voice_guidance_volume;
                self.reported(Feature::VoiceGuidanceVolume, control, volume)?;
                let step = step(control, value, VOLUME_STEP_LAST)?;
                let volume = i8::try_from(step).unwrap_or(i8::MAX) - VOLUME_STEPS_EACH_WAY;
                Ok(Change::VoiceGuidanceVolume(volume))
            }
            Control::SpeakToChat => {
                self.reported(Feature::SpeakToChat, control, held.speak_to_chat)?;
                Ok(Change::SpeakToChat(on_off(control, value)?))
            }
            Control::SpeakToChatSensitivity | Control::SpeakToChatTimeout => {
                self.speak_to_chat_tuning_change(control, value)
            }
            Control::PauseWhenTakenOff => {
                let pauses = held.pause_when_taken_off;
                self.reported(Feature::PauseWhenTakenOff, control, pauses)?;
                Ok(Change::PauseWhenTakenOff(on_off(control, value)?))
            }
        }
    }

    fn noise_change(
        &self,
        generation: Generation,
        control: Control,
        value: &Value,
    ) -> Result<Change, Refused> {
        let reported = self.reported(Feature::Noise, control, self.readings.noise)?;
        let held = match self.wire.latest_set(Query::Noise(generation)) {
            Some(Change::Noise(asked)) => asked,
            _ => reported,
        };
        let noise = match control {
            Control::AmbientLevel => held.with_level(step(control, value, AMBIENT_LEVEL_AT_MOST)?),
            Control::FocusOnVoice => held.with_voice(on_off(control, value)?),
            _ => {
                let modes = held.modes();
                let mode = value.as_str().and_then(NoiseMode::from_key);
                let noise = mode.and_then(|mode| held.with_mode(mode));
                let offered = modes.iter().copied().map(NoiseMode::key);
                noise.ok_or_else(|| Refused::not_one_of(control.word(), offered))?
            }
        };
        Ok(Change::Noise(noise))
    }

    fn eq_change(
        &self,
        generation: Generation,
        control: Control,
        value: &Value,
    ) -> Result<Change, Refused> {
        let held = self.reported(Feature::Eq, control, self.readings.eq)?;
        let Control::EqBand(band) = control else {
            let offered = self.eq_presets_offered();
            let preset = picked(control, &offered, value)?;
            return Ok(Change::EqPreset(generation, preset));
        };
        let last = self.eq_step_last().filter(|_| band < held.values.count);
        let last = last.ok_or(Refused::NotOnThisModel(control.word()))?;
        let mut values = match self.wire.latest_set(Query::Eq(generation)) {
            Some(Change::EqValues(asked)) => asked,
            _ => held.values,
        };
        values.steps[band] = step(control, value, last)?;
        Ok(Change::EqValues(values))
    }

    fn switch_change(
        &self,
        generation: Generation,
        named: Named,
        control: Control,
        value: &Value,
    ) -> Result<Change, Refused> {
        let slot = self.readings.slot_of(named);
        let slot = slot.ok_or(Refused::NotReported(control.word()))?;
        self.reported(
            Feature::Switches(slot),
            control,
            self.readings.switch(named),
        )?;
        Ok(Change::Switch {
            generation,
            slot,
            on: on_off(control, value)?,
        })
    }

    fn speak_to_chat_tuning_change(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Change, Refused> {
        let tuning = self.readings.speak_to_chat_tuning;
        let reported = self.reported(Feature::SpeakToChat, control, tuning)?;
        let (sensitivity, timeout) = match self.wire.latest_set(Query::SpeakToChatTuning) {
            Some(Change::SpeakToChatTuning {
                sensitivity,
                timeout,
            }) => (sensitivity, timeout),
            _ => reported,
        };
        Ok(if control == Control::SpeakToChatSensitivity {
            Change::SpeakToChatTuning {
                sensitivity: picked(control, choices::SENSITIVITIES, value)?,
                timeout,
            }
        } else {
            Change::SpeakToChatTuning {
                sensitivity,
                timeout: picked(control, choices::TIMEOUTS, value)?,
            }
        })
    }

    pub(super) fn eq_presets_offered(&self) -> Vec<Choice<u8>> {
        let offer = self.readings.eq_offer.as_ref();
        offer.map_or_else(Vec::new, |offer| {
            choices::offered(choices::EQ_PRESETS, &offer.presets)
        })
    }

    pub(super) fn auto_power_off_codes(&self) -> Vec<u8> {
        match self.generation {
            Some(Generation::V1) => {
                let offer = self.readings.auto_power_off_offer.as_ref();
                offer.cloned().unwrap_or_default()
            }
            Some(Generation::V2) => choices::AUTO_POWER_OFF_V2.to_vec(),
            None => Vec::new(),
        }
    }

    fn auto_power_off_offered(&self) -> Vec<Choice<u8>> {
        choices::offered(choices::AUTO_POWER_OFF, &self.auto_power_off_codes())
    }

    pub(super) fn eq_step_last(&self) -> Option<u8> {
        let offer = self.readings.eq_offer.as_ref()?;
        let held: Eq = self.readings.eq?;
        let adjustable = self.generation == Some(Generation::V2)
            && EQ_VALUE_COUNTS.contains(&offer.values)
            && held.values.count == offer.values
            && offer.steps >= EQ_STEPS_AT_LEAST
            && offer.steps % 2 == 1;
        adjustable.then(|| offer.steps - 1)
    }
}
