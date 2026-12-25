use mars_ext_accessory::Cell;
use mars_ext_accessory::choices::Held;
use mars_ext_accessory::choices::by_wire;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Control;
use super::Headset;
use super::Refusal;
use crate::choices;
use crate::model::Access;
use crate::readings::Band;
use crate::readings::Battery;
use crate::readings::Cnc;
use crate::readings::Slot;

const WRONG_LENGTH: u8 = 1;
const NO_BLOCK: u8 = 3;
const NO_FUNCTION: u8 = 4;
const NEEDS_SIGN_IN: u8 = 5;
const VALUE_NOT_ALLOWED: u8 = 6;
const NOT_IN_THIS_STATE: u8 = 10;
const NOT_IN_THIS_STATE_EITHER: u8 = 15;

impl Headset {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let heard = &self.heard;
        let battery = battery_shown(heard.battery);
        let all = |_: u8| true;
        let self_voice = self.written(Control::SelfVoice, heard.self_voice);
        let auto_off = self.written(Control::AutoOff, heard.auto_off);
        json!({
            "link": self.link.word(),
            "noun": self.model.noun(),
            "battery": battery.levels(),
            "charging": battery.charging(),
            "mode": self.written(Control::Mode, heard.mode).map(|mode| self.mode_view(mode)),
            "anr": self.written(Control::Anr, heard.anr).map(|anr| {
                choices::view(choices::ANR, |mode| anr.accepts(mode), Some(anr.value))
            }),
            "cnc_level": self.written(Control::CncLevel, heard.cnc).and_then(cnc_level_view),
            "eq_bass": self.band_view(Band::Bass),
            "eq_mid": self.band_view(Band::Mid),
            "eq_treble": self.band_view(Band::Treble),
            "self_voice": self_voice
                .map(|level| choices::view(choices::SELF_VOICE, all, Some(level))),
            "auto_off": auto_off.map(|minutes| {
                choices::view(choices::AUTO_OFF_QC35, all, u8::try_from(minutes).ok())
            }),
            "shortcut": self.shortcut_view(),
            "language": self.language_view(),
            "switches": self.switches(),
            "status": self.status(),
            "about": self.about(),
            "refused": self.refused.map(|refusal| self.refusal_view(refusal)),
            "ringing": false,
        })
    }

    pub(super) fn written<T>(&self, control: Control, reading: Option<T>) -> Option<T> {
        reading.filter(|_| self.access(control) == Access::Write)
    }

    fn mode_view(&self, mode: u8) -> Value {
        let slots = self.mode_slots();
        let keys: Vec<String> = slots.iter().map(|slot| Slot::key_of(slot.index)).collect();
        let offered = keys.iter().zip(&slots);
        let held = offered.clone().find(|(_, slot)| slot.index == mode);
        let held = held.map_or(Held::Unnamed, |(key, slot)| Held::Named {
            key: key.as_str(),
            name: slot.name.as_str(),
        });
        let offered = offered.map(|(key, slot)| (key.as_str(), slot.name.as_str()));
        mars_ext_accessory::choices::view(offered, held)
    }

    fn band_view(&self, band: Band) -> Option<Value> {
        let held = self.written(Control::Eq(band), self.heard.band(band));
        let level = held.filter(|level| level.centred())?;
        let most = 2 * i16::from(level.most);
        let above_least = i16::from(level.current) - i16::from(level.least);
        let value = Some(above_least).filter(|value| (0..=most).contains(value));
        Some(json!({"value": value, "max": most}))
    }

    fn shortcut_view(&self) -> Option<Value> {
        let shortcut = self.written(Control::Shortcut, self.heard.shortcut)?;
        let button = by_wire(choices::BUTTONS, shortcut.button)?;
        let offered = |action: u8| shortcut.offers(action);
        let mut view = choices::view(choices::ACTIONS, offered, Some(shortcut.action));
        view["name"] = Value::from(button.name);
        Some(view)
    }

    fn language_view(&self) -> Option<Value> {
        let prompts = self.written(Control::Language, self.heard.prompts)?;
        let spoken = |language: u8| prompts.speaks(language);
        let any = choices::LANGUAGES.iter().any(|choice| spoken(choice.wire));
        any.then(|| choices::view(choices::LANGUAGES, spoken, Some(prompts.language)))
    }

    fn switches(&self) -> Value {
        let heard = &self.heard;
        let cnc = self.written(Control::NoiseCancelling, heard.cnc);
        let multipoint = self.written(Control::Multipoint, heard.multipoint);
        let prompts = self.written(Control::VoicePrompts, heard.prompts);
        let switches = [
            (
                Control::NoiseCancelling,
                cnc.filter(|cnc| cnc.switchable).map(|cnc| cnc.on),
            ),
            (
                Control::Multipoint,
                multipoint
                    .filter(|held| held.switchable)
                    .map(|held| held.on),
            ),
            (
                Control::VoicePrompts,
                prompts.filter(|held| held.toggleable).map(|held| held.on),
            ),
        ];
        let reported: Map<String, Value> = switches
            .into_iter()
            .filter_map(|(control, on)| Some((control.word().to_string(), Value::Bool(on?))))
            .collect();
        Value::Object(reported)
    }

    fn about(&self) -> Vec<Value> {
        let firmware = self.heard.firmware.as_deref();
        let line = |version: &str| json!({"key": "firmware", "name": "Firmware version", "value": version});
        firmware.map(line).into_iter().collect()
    }

    fn refusal_view(&self, refusal: Refusal) -> Value {
        let noun = self.model.noun();
        let message = match refusal.code {
            Some(WRONG_LENGTH) => Some(format!("The {noun} didn't understand the change")),
            Some(NO_BLOCK | NO_FUNCTION) => Some(format!("These {noun} don't have this setting")),
            Some(NEEDS_SIGN_IN) => Some(format!("Only the Bose app can change this on the {noun}")),
            Some(VALUE_NOT_ALLOWED) => Some(format!("The {noun} don't allow that value right now")),
            Some(NOT_IN_THIS_STATE | NOT_IN_THIS_STATE_EITHER) => {
                Some(format!("The {noun} can't change this right now"))
            }
            Some(_) | None => None,
        };
        json!({"control": refusal.control.word(), "message": message})
    }
}

fn battery_shown(battery: Battery) -> mars_ext_accessory::Battery {
    let cell = |level: Option<u8>| {
        level.map(|level| Cell {
            level,
            charging: false,
        })
    };
    mars_ext_accessory::Battery {
        single: cell(battery.single),
        left: cell(battery.left),
        right: cell(battery.right),
        case: cell(battery.case),
    }
}

fn cnc_level_view(cnc: Cnc) -> Option<Value> {
    let shown = cnc.on.then_some(cnc)?;
    Some(json!({"value": shown.level()?, "max": shown.most()?}))
}
