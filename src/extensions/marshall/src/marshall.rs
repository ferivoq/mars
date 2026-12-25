use mars_ext_accessory::Accessory;
use mars_ext_accessory::Characteristics;
use mars_ext_accessory::Gatt;
use mars_ext_accessory::Heard;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Operation;
use mars_ext_accessory::Refused;
use serde_json::Value;
use tokio::time::Instant;

use super::advert;
use super::characteristic;
use super::characteristic::Characteristic;
use super::custom_eq::Band;
use super::forbidden;
use super::readings::Readings;
use super::request::Request;
use super::switch::Switch;

mod controls;
mod requests;
mod view;

const TOPIC: &str = "marshall";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Tone,
    Noise,
    CancellingLevel,
    TransparencyLevel,
    Bass,
    Treble,
    Preset,
    Slot,
    Band(Band),
    Placement,
    Preservation,
    Switch(Switch),
}

impl Control {
    const PLAIN: [Control; 10] = [
        Control::Tone,
        Control::Noise,
        Control::CancellingLevel,
        Control::TransparencyLevel,
        Control::Bass,
        Control::Treble,
        Control::Preset,
        Control::Slot,
        Control::Placement,
        Control::Preservation,
    ];

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Control> {
        let mut plain = Control::PLAIN.into_iter();
        let plain = plain.find(|control| control.word() == word);
        let band = || Band::from_word(word).map(Control::Band);
        let switch = || Switch::from_word(word).map(Control::Switch);
        plain.or_else(band).or_else(switch)
    }

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Control::Tone => "tone",
            Control::Noise => "noise",
            Control::CancellingLevel => "anc_level",
            Control::TransparencyLevel => "transparency_level",
            Control::Bass => "bass",
            Control::Treble => "treble",
            Control::Preset => "eq",
            Control::Slot => "eq_slot",
            Control::Band(band) => band.word(),
            Control::Placement => "placement",
            Control::Preservation => "battery_preservation",
            Control::Switch(switch) => switch.word(),
        }
    }

    #[must_use]
    fn characteristic(self) -> Characteristic {
        match self {
            Control::Tone => Characteristic::Tone,
            Control::Noise => Characteristic::Noise,
            Control::CancellingLevel => Characteristic::Cancelling,
            Control::TransparencyLevel => Characteristic::Transparency,
            Control::Bass | Control::Treble => Characteristic::TwoBand,
            Control::Preset | Control::Slot => Characteristic::Equalizer,
            Control::Band(_) => Characteristic::CustomEq,
            Control::Placement => Characteristic::Placement,
            Control::Preservation => Characteristic::Preservation,
            Control::Switch(switch) => switch.characteristic(),
        }
    }
}

pub(super) struct Marshall {
    link: Link,
    readings: Readings,
}

impl Marshall {
    fn settle(&mut self) {
        if !self.readings.is_present() || !matches!(self.link, Link::Trying { .. }) {
            return;
        }
        if !self.readings.has_a_control() {
            self.link = Link::Unsupported;
            return;
        }
        if !self.readings.is_settled() {
            return;
        }
        if !self.controls().is_empty() {
            self.link = Link::Ready;
        } else if self.readings.failed_a_control() {
            self.link_lost(Instant::now());
        } else {
            self.link = Link::Unsupported;
        }
    }
}

impl Accessory for Marshall {
    type Transport = Gatt;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Characteristics = Characteristics {
        uuids: characteristic::USED,
        is_advert_of: advert::is_advert_of,
    };
    const TOPIC: &'static str = TOPIC;

    fn of_product(_product: &str) -> Marshall {
        Marshall {
            link: Link::Trying { retries_made: 0 },
            readings: Readings::default(),
        }
    }

    fn services_read(&mut self, _uuids: &[String]) {}

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.readings = Readings::default();
    }

    fn received(&mut self, message: &Heard) {
        match message {
            Heard::Present(found) => self.readings.present(found),
            Heard::Value {
                characteristic,
                value,
            } => {
                if let Some(named) = Characteristic::by_uuid(characteristic) {
                    self.readings.heard(named, value);
                }
            }
            Heard::ReadFailed { characteristic } => {
                if let Some(named) = Characteristic::by_uuid(characteristic) {
                    log::info!("the accessory did not give its {named:?}");
                    self.readings.failed(named);
                }
            }
        }
        self.settle();
    }

    fn to_ask(&self) -> Vec<Request> {
        let owed = self.readings.owed();
        owed.into_iter().map(Request::Read).collect()
    }

    fn ask_no_more(&mut self) {}

    fn page_shown(&mut self) {
        self.readings.read_what_may_have_changed();
    }

    fn unsure_of(&mut self, request: Request) {
        let (Request::Read(place) | Request::Write(place, _)) = request;
        self.readings.read_again(place.characteristic);
    }

    fn control(word: &str) -> Option<Control> {
        Control::from_word(word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.request_to_set(control, value)
    }

    fn framed(request: Request) -> Result<Operation, NeverSent> {
        let operation = request.operation();
        operation.map_err(|never_written| NeverSent(never_written.to_string()))
    }

    fn never_sent(frame: &Operation) -> bool {
        forbidden::never_sent(frame)
    }

    fn sent(&mut self, request: Request) {
        match request {
            Request::Read(place) => self.readings.asked(place.characteristic),
            Request::Write(place, written) => {
                self.readings
                    .wrote(place.characteristic, written.as_slice());
            }
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
