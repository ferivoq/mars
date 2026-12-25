use mars_ext_accessory::Found;

use super::characteristic::Characteristic;
use super::equalizer;
use super::equalizer::Equalizer;
use super::pick;
use super::preservation;
use super::request::Place;

const CONTROLS: [Characteristic; 9] = [
    Characteristic::Tone,
    Characteristic::Stack,
    Characteristic::Noise,
    Characteristic::TwoBand,
    Characteristic::Equalizer,
    Characteristic::Placement,
    Characteristic::NightMode,
    Characteristic::TouchLock,
    Characteristic::Preservation,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Reading {
    #[default]
    Unasked,
    Asked,
    Heard(Vec<u8>),
    Failed,
}

#[derive(Debug, Default)]
pub(super) struct Readings {
    present: bool,
    found: [Option<Found>; Characteristic::COUNT],
    states: [Reading; Characteristic::COUNT],
    again: [bool; Characteristic::COUNT],
}

impl Readings {
    pub(super) fn present(&mut self, found: &[Found]) {
        self.present = true;
        for characteristic in Characteristic::ALL {
            let mut preferred = characteristic.uuids().iter();
            let first =
                preferred.find_map(|uuid| found.iter().find(|one| one.characteristic == *uuid));
            self.found[characteristic.index()] = first.copied();
        }
        let mut parts = Characteristic::BATTERY_PARTS.into_iter();
        let in_parts = parts.any(|part| self.found[part.index()].is_some());
        let whole = &mut self.found[Characteristic::Battery.index()];
        if in_parts || whole.is_some_and(|whole| whole.repeated) {
            *whole = None;
        }
    }

    #[must_use]
    pub(super) fn is_present(&self) -> bool {
        self.present
    }

    #[must_use]
    pub(super) fn place(&self, characteristic: Characteristic) -> Option<Place> {
        let found = self.found[characteristic.index()]?;
        let usable = found.read && (found.write || !characteristic.is_written());
        usable.then_some(Place {
            characteristic,
            uuid: found.characteristic,
        })
    }

    #[must_use]
    pub(super) fn value(&self, characteristic: Characteristic) -> Option<&[u8]> {
        self.place(characteristic)?;
        match &self.states[characteristic.index()] {
            Reading::Heard(value) => Some(value),
            Reading::Unasked | Reading::Asked | Reading::Failed => None,
        }
    }

    #[must_use]
    pub(super) fn has_a_control(&self) -> bool {
        let mut controls = CONTROLS.into_iter();
        controls.any(|control| self.place(control).is_some())
    }

    #[must_use]
    pub(super) fn failed_a_control(&self) -> bool {
        let mut controls = CONTROLS.into_iter();
        controls.any(|control| {
            let failed = self.states[control.index()] == Reading::Failed;
            failed && self.place(control).is_some()
        })
    }

    #[must_use]
    pub(super) fn owed(&self) -> Vec<Place> {
        let all = Characteristic::ALL.into_iter();
        let owed = all.filter(|characteristic| {
            let at = characteristic.index();
            self.states[at] == Reading::Unasked || self.again[at]
        });
        owed.filter_map(|characteristic| self.wanted(characteristic))
            .collect()
    }

    #[must_use]
    pub(super) fn is_settled(&self) -> bool {
        let mut all = Characteristic::ALL.into_iter();
        all.all(|characteristic| {
            let answered = matches!(
                self.states[characteristic.index()],
                Reading::Heard(_) | Reading::Failed
            );
            answered || self.wanted(characteristic).is_none()
        })
    }

    pub(super) fn asked(&mut self, characteristic: Characteristic) {
        let at = characteristic.index();
        self.again[at] = false;
        if self.states[at] == Reading::Unasked {
            self.states[at] = Reading::Asked;
        }
    }

    pub(super) fn heard(&mut self, characteristic: Characteristic, value: &[u8]) {
        self.hold(characteristic, value.to_vec());
    }

    pub(super) fn failed(&mut self, characteristic: Characteristic) {
        let reading = &mut self.states[characteristic.index()];
        if !matches!(reading, Reading::Heard(_)) {
            *reading = Reading::Failed;
        }
    }

    pub(super) fn wrote(&mut self, characteristic: Characteristic, written: &[u8]) {
        let at = characteristic.index();
        let Some(found) = self.found[at] else {
            return;
        };
        let held = match (characteristic, &self.states[at]) {
            (Characteristic::Equalizer, Reading::Heard(value)) => equalizer::after(value, written),
            (Characteristic::Preservation, Reading::Heard(value)) => {
                pick::sole(written).and_then(|level| preservation::with_level(value, level))
            }
            (Characteristic::Equalizer | Characteristic::Preservation, _) => None,
            (_, _) => Some(written.to_vec()),
        };
        if let Some(held) = held {
            self.hold(characteristic, held);
        }
        self.again[at] |= !found.notify;
    }

    pub(super) fn read_again(&mut self, characteristic: Characteristic) {
        self.again[characteristic.index()] = true;
    }

    pub(super) fn read_what_may_have_changed(&mut self) {
        for characteristic in Characteristic::ALL {
            let at = characteristic.index();
            let pushed = self.found[at].is_some_and(|found| found.notify);
            let is_known = pushed || characteristic.never_changes();
            self.again[at] |= match self.states[at] {
                Reading::Heard(_) => !is_known,
                Reading::Failed => true,
                Reading::Unasked | Reading::Asked => false,
            };
        }
    }

    fn hold(&mut self, characteristic: Characteristic, value: Vec<u8>) {
        self.states[characteristic.index()] = Reading::Heard(value);
        if characteristic == Characteristic::Equalizer && self.custom_is_on() {
            self.read_again(Characteristic::CustomEq);
        }
    }

    fn wanted(&self, characteristic: Characteristic) -> Option<Place> {
        let needed = self.has_a_control()
            && match characteristic {
                Characteristic::Transparency | Characteristic::Cancelling => {
                    self.place(Characteristic::Noise).is_some()
                }
                Characteristic::CustomEq => self.custom_is_on(),
                _ => true,
            };
        self.place(characteristic).filter(|_| needed)
    }

    fn custom_is_on(&self) -> bool {
        let held = self.value(Characteristic::Equalizer);
        held.and_then(Equalizer::read)
            .is_some_and(Equalizer::is_custom)
    }
}
