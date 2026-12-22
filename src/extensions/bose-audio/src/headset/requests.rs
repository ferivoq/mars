use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::by_key;
use mars_ext_accessory::choices::by_wire;
use serde_json::Value;

use super::Control;
use super::Headset;
use crate::choices;
use crate::model::Access;
use crate::readings::Band;
use crate::readings::Slot;
use crate::request::Request;

const ON_OR_OFF: &str = "true or false";
const CNC_IS_OFF: &str = "noise cancelling is off";

impl Headset {
    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        self.writable(control)?;
        match control {
            Control::Mode => self.mode_request(value),
            Control::NoiseCancelling => self.noise_cancelling_request(value),
            Control::CncLevel => self.cnc_level_request(value),
            Control::Anr => self.anr_request(value),
            Control::Eq(band) => self.band_request(band, value),
            Control::Multipoint => self.multipoint_request(value),
            Control::SelfVoice => {
                reported(control, self.heard.self_voice)?;
                let level = chosen(control, value, choices::SELF_VOICE, |_| true)?;
                Ok(Request::SelfVoice(level.wire))
            }
            Control::AutoOff => {
                reported(control, self.heard.auto_off)?;
                let minutes = chosen(control, value, choices::AUTO_OFF_QC35, |_| true)?;
                Ok(Request::AutoOff(minutes.wire))
            }
            Control::Shortcut => self.shortcut_request(value),
            Control::VoicePrompts | Control::Language => self.prompts_request(control, value),
        }
    }

    fn writable(&self, control: Control) -> Result<(), Refused> {
        match self.link {
            Link::Unsupported => Err(Refused::UnsupportedModel),
            Link::Ready if self.access(control) == Access::Write => Ok(()),
            Link::Ready => Err(Refused::NotOnThisModel(control.word())),
            Link::Trying { .. }
            | Link::Waiting { .. }
            | Link::Disconnected
            | Link::NeedsSetup
            | Link::Failed => Err(Refused::NotReady),
        }
    }

    pub(super) fn mode_slots(&self) -> Vec<Slot> {
        if self.heard.slots.is_empty() {
            Slot::always_there()
        } else {
            self.heard.slots.clone()
        }
    }

    fn mode_request(&self, value: &Value) -> Result<Request, Refused> {
        let control = Control::Mode;
        reported(control, self.heard.mode)?;
        let slots = self.mode_slots();
        let keys: Vec<String> = slots.iter().map(|slot| Slot::key_of(slot.index)).collect();
        let asked = value.as_str();
        let at = asked.and_then(|asked| keys.iter().position(|key| key == asked));
        let slot = at.and_then(|at| slots.get(at));
        let bad = || Refused::not_one_of(control.word(), keys.iter().map(String::as_str));
        slot.map(|slot| Request::SwitchMode(slot.index))
            .ok_or_else(bad)
    }

    fn noise_cancelling_request(&self, value: &Value) -> Result<Request, Refused> {
        let control = Control::NoiseCancelling;
        let cnc = reported(control, self.heard.cnc.filter(|cnc| cnc.switchable))?;
        let on = switched(control, value)?;
        Ok(Request::Cnc { step: cnc.step, on })
    }

    fn cnc_level_request(&self, value: &Value) -> Result<Request, Refused> {
        let control = Control::CncLevel;
        let cnc = reported(control, self.heard.cnc)?;
        if !cnc.on {
            return Err(Refused::NotWhile(CNC_IS_OFF));
        }
        let most = reported(control, cnc.most())?;
        let level = stepped(control, value, most)?;
        Ok(Request::Cnc {
            step: most - level,
            on: true,
        })
    }

    fn anr_request(&self, value: &Value) -> Result<Request, Refused> {
        let anr = reported(Control::Anr, self.heard.anr)?;
        let mode = chosen(Control::Anr, value, choices::ANR, |wire| anr.accepts(wire))?;
        Ok(Request::Anr(mode.wire))
    }

    fn band_request(&self, band: Band, value: &Value) -> Result<Request, Refused> {
        let control = Control::Eq(band);
        let held = self.heard.band(band).filter(|level| level.centred());
        let level = reported(control, held)?;
        let span = reported(control, level.most.checked_mul(2))?;
        let asked = stepped(control, value, span.unsigned_abs())?;
        let above_least = i16::from(asked) + i16::from(level.least);
        let value = reported(control, i8::try_from(above_least).ok())?;
        Ok(Request::Eq { band, value })
    }

    fn multipoint_request(&self, value: &Value) -> Result<Request, Refused> {
        let control = Control::Multipoint;
        let held = self.heard.multipoint;
        reported(control, held.filter(|multipoint| multipoint.switchable))?;
        Ok(Request::Multipoint(switched(control, value)?))
    }

    fn shortcut_request(&self, value: &Value) -> Result<Request, Refused> {
        let control = Control::Shortcut;
        let named = |button: u8| by_wire(choices::BUTTONS, button).is_some();
        let held = self.heard.shortcut;
        let shortcut = reported(control, held.filter(|shortcut| named(shortcut.button)))?;
        let offered = |action: u8| shortcut.offers(action);
        let action = chosen(control, value, choices::ACTIONS, offered)?;
        Ok(Request::Shortcut {
            button: shortcut.button,
            event: shortcut.event,
            action: action.wire,
        })
    }

    fn prompts_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        let prompts = reported(control, self.heard.prompts)?;
        if control == Control::VoicePrompts {
            reported(control, prompts.toggleable.then_some(()))?;
            let on = switched(control, value)?;
            let language = prompts.language;
            return Ok(Request::Prompts { on, language });
        }
        let spoken = |language: u8| prompts.speaks(language);
        let language = chosen(control, value, choices::LANGUAGES, spoken)?.wire;
        let on = prompts.on;
        Ok(Request::Prompts { on, language })
    }
}

fn reported<T>(control: Control, reading: Option<T>) -> Result<T, Refused> {
    reading.ok_or(Refused::NotReported(control.word()))
}

fn bad_value(control: Control, takes: String) -> Refused {
    Refused::BadValue {
        control: control.word(),
        takes,
    }
}

fn switched(control: Control, value: &Value) -> Result<bool, Refused> {
    let on = value.as_bool();
    on.ok_or_else(|| bad_value(control, ON_OR_OFF.to_string()))
}

fn stepped(control: Control, value: &Value, most: u8) -> Result<u8, Refused> {
    let asked = value.as_u64().and_then(|asked| u8::try_from(asked).ok());
    let step = asked.filter(|step| *step <= most);
    step.ok_or_else(|| bad_value(control, format!("a whole number from 0 to {most}")))
}

fn chosen(
    control: Control,
    value: &Value,
    table: &[Choice<u8>],
    offered: impl Fn(u8) -> bool,
) -> Result<Choice<u8>, Refused> {
    let asked = value.as_str();
    let choice = asked.and_then(|key| by_key(table, key));
    let choice = choice.filter(|choice| offered(choice.wire));
    choice.ok_or_else(|| {
        let listed = table.iter().filter(|choice| offered(choice.wire));
        Refused::not_one_of(control.word(), listed.map(|choice| choice.key))
    })
}
