use mars_ext_accessory::Link;
use mars_ext_accessory::Refused;
use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use serde_json::Value;

use super::Control;
use super::Marshall;
use crate::characteristic::Characteristic;
use crate::custom_eq;
use crate::custom_eq::Band;
use crate::equalizer;
use crate::equalizer::Equalizer;
use crate::noise;
use crate::pick;
use crate::placement::PLACEMENTS;
use crate::preservation;
use crate::request::Request;
use crate::request::Written;
use crate::stack::Stack;
use crate::switch::Switch;
use crate::tone::TONES;
use crate::two_band;
use crate::two_band::TwoBand;

const NOT_CANCELLING: &str = "noise cancellation is off";
const NOT_TRANSPARENT: &str = "transparency is off";
const FIRST_SLOT: &str = "the first equalizer is picked";
const NOT_CUSTOM: &str = "the equalizer preset is not Custom";

impl Marshall {
    pub(super) fn request_to_set(
        &self,
        control: Control,
        value: &Value,
    ) -> Result<Request, Refused> {
        match self.link {
            Link::Ready => {}
            Link::Unsupported => return Err(Refused::UnsupportedModel),
            _ => return Err(Refused::NotReady),
        }
        let place = self.readings.place(control.characteristic());
        let place = place.ok_or_else(|| Refused::NotOnThisModel(control.word()))?;
        let held = self.readings.value(place.characteristic);
        let sole = held.and_then(pick::sole);
        let written = match control {
            Control::Tone => one_of(control, TONES, sole, value),
            Control::Noise => one_of(control, noise::MODES, sole, value),
            Control::Placement => one_of(control, PLACEMENTS, sole, value),
            Control::Preservation => {
                let level = held.and_then(preservation::level);
                one_of(control, preservation::LEVELS, level, value)
            }
            Control::CancellingLevel => self.asked_level(control, noise::CANCELLING, held, value),
            Control::TransparencyLevel => {
                self.asked_level(control, noise::TRANSPARENCY, held, value)
            }
            Control::Bass | Control::Treble => two_bands(control, held, value),
            Control::Preset => preset(held, value),
            Control::Slot => slot(held, value),
            Control::Band(band) => self.asked_band(band, held, value),
            Control::Switch(switch) => switched(switch, held, value),
        }?;
        Ok(Request::Write(place, written))
    }

    fn asked_level(
        &self,
        control: Control,
        mode: u8,
        held: Option<&[u8]>,
        value: &Value,
    ) -> Result<Written, Refused> {
        let held = held.and_then(|held| pick::level(held, noise::HIGHEST_LEVEL));
        held.ok_or_else(|| Refused::NotReported(control.word()))?;
        let in_mode = self
            .readings
            .value(Characteristic::Noise)
            .and_then(pick::sole);
        if in_mode != Some(mode) {
            let not_while = if mode == noise::CANCELLING {
                NOT_CANCELLING
            } else {
                NOT_TRANSPARENT
            };
            return Err(Refused::NotWhile(not_while));
        }
        Ok(Written::of([level(control, noise::HIGHEST_LEVEL, value)?]))
    }

    fn asked_band(
        &self,
        band: Band,
        held: Option<&[u8]>,
        value: &Value,
    ) -> Result<Written, Refused> {
        let equalizer = self.readings.value(Characteristic::Equalizer);
        let equalizer = equalizer
            .and_then(Equalizer::read)
            .ok_or(Refused::NotReady)?;
        if !equalizer.is_custom() {
            return Err(Refused::NotWhile(NOT_CUSTOM));
        }
        let bands = held.and_then(custom_eq::read).ok_or(Refused::NotReady)?;
        let level = level(Control::Band(band), custom_eq::HIGHEST, value)?;
        Ok(Written::of(custom_eq::with_band(bands, band, level)))
    }
}

fn one_of(
    control: Control,
    table: &[Choice<u8>],
    held: Option<u8>,
    value: &Value,
) -> Result<Written, Refused> {
    held.ok_or_else(|| Refused::NotReported(control.word()))?;
    let asked = value.as_str().and_then(|key| choices::by_key(table, key));
    let asked = asked.ok_or_else(|| not_one_of(control, table.iter()))?;
    Ok(Written::of([asked.wire]))
}

fn two_bands(control: Control, held: Option<&[u8]>, value: &Value) -> Result<Written, Refused> {
    let held = held.and_then(TwoBand::read).ok_or(Refused::NotReady)?;
    let level = level(control, two_band::HIGHEST, value)?;
    let asked = if control == Control::Bass {
        TwoBand {
            bass: level,
            ..held
        }
    } else {
        TwoBand {
            treble: level,
            ..held
        }
    };
    Ok(Written::of(asked.written()))
}

fn preset(held: Option<&[u8]>, value: &Value) -> Result<Written, Refused> {
    let held = held.and_then(Equalizer::read).ok_or(Refused::NotReady)?;
    if !held.takes_a_preset() {
        return Err(Refused::NotWhile(FIRST_SLOT));
    }
    let offered = || held.presets.iter().filter(|preset| held.offers(preset));
    let asked = value.as_str();
    let asked = asked.and_then(|key| offered().find(|preset| preset.key == key));
    let asked = asked.ok_or_else(|| not_one_of(Control::Preset, offered()))?;
    Ok(Written::of(held.to_set(asked.wire)))
}

fn slot(held: Option<&[u8]>, value: &Value) -> Result<Written, Refused> {
    let held = held.and_then(Equalizer::read).ok_or(Refused::NotReady)?;
    let offered = || equalizer::SLOTS.iter().filter(|slot| held.has_slot(slot));
    let asked = value.as_str();
    let asked = asked.and_then(|key| offered().find(|slot| slot.key == key));
    let asked = asked.ok_or_else(|| not_one_of(Control::Slot, offered()))?;
    Ok(Written::of(equalizer::to_pick(asked.wire)))
}

fn switched(switch: Switch, held: Option<&[u8]>, value: &Value) -> Result<Written, Refused> {
    let control = Control::Switch(switch);
    let reported = match switch {
        Switch::Stack => held.and_then(Stack::read).is_some(),
        Switch::NightMode | Switch::TouchLock => held.and_then(pick::flag).is_some(),
    };
    if !reported {
        return Err(Refused::NotReported(control.word()));
    }
    let on = value.as_bool();
    let on = on.ok_or_else(|| bad_value(control, "true or false".into()))?;
    Ok(Written::of([u8::from(on)]))
}

fn level(control: Control, highest: u8, value: &Value) -> Result<u8, Refused> {
    let level = value.as_u64().and_then(|level| u8::try_from(level).ok());
    let level = level.filter(|level| *level <= highest);
    level.ok_or_else(|| bad_value(control, format!("a level from 0 to {highest}")))
}

fn not_one_of<'a>(control: Control, offered: impl Iterator<Item = &'a Choice<u8>>) -> Refused {
    Refused::not_one_of(control.word(), offered.map(|choice| choice.key))
}

fn bad_value(control: Control, takes: String) -> Refused {
    Refused::BadValue {
        control: control.word(),
        takes,
    }
}
