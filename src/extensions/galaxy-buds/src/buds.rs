use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use serde_json::Value;

use super::about::Answer;
use super::about::Detail;
use super::forbidden;
use super::frame::Frame;
use super::frame::Frames;
use super::message::Battery;
use super::message::Charging;
use super::message::Heard;
use super::message::Request;
use super::model;
use super::model::Model;
use super::settings::Setting;
use super::settings::Settings;
use super::settings::Side;
use super::switch::Switch;

mod requests;
mod view;

const SERVICE: &str = "2e73a4ad-332d-41fc-90e2-16bef06523f2";
const PROFILE_PATH: &str = "/com/marslinux/ext/galaxy_buds/profile";
const TOPIC: &str = "buds";
const CYCLE_MODES_AT_LEAST: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Noise,
    NoiseCycle(Side),
    AmbientLevel,
    AncLevel,
    Balance,
    Equalizer,
    TouchHold(Side),
    Switch(Switch),
}

impl Control {
    const NOT_SWITCHES: [Control; 9] = [
        Control::Noise,
        Control::NoiseCycle(Side::Left),
        Control::NoiseCycle(Side::Right),
        Control::AmbientLevel,
        Control::AncLevel,
        Control::Balance,
        Control::Equalizer,
        Control::TouchHold(Side::Left),
        Control::TouchHold(Side::Right),
    ];

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Control> {
        let mut not_switches = Control::NOT_SWITCHES.into_iter();
        let not_switch = not_switches.find(|control| control.word() == word);
        not_switch.or_else(|| Switch::from_word(word).map(Control::Switch))
    }

    fn word(self) -> &'static str {
        match self {
            Control::Noise => "noise",
            Control::NoiseCycle(Side::Left) => "noise_cycle_left",
            Control::NoiseCycle(Side::Right) => "noise_cycle_right",
            Control::AmbientLevel => "ambient_level",
            Control::AncLevel => "anc_level",
            Control::Balance => "balance",
            Control::Equalizer => "eq",
            Control::TouchHold(Side::Left) => "touch_hold_left",
            Control::TouchHold(Side::Right) => "touch_hold_right",
            Control::Switch(switch) => switch.word(),
        }
    }
}

pub(super) struct Buds {
    product: String,
    model: Model,
    link: Link,
    settings: Option<Settings>,
    battery: Battery,
    charging: Charging,
    ringing: bool,
    details_asked: Vec<Detail>,
    about: Vec<Answer>,
}

impl Buds {
    #[must_use]
    pub(super) fn connecting(model: Model) -> Buds {
        Buds {
            product: String::new(),
            model,
            link: Link::Trying { retries_made: 0 },
            settings: None,
            battery: Battery::default(),
            charging: Charging::default(),
            ringing: false,
            details_asked: Vec::new(),
            about: Vec::new(),
        }
    }

    pub(super) fn identified(&mut self, model: Model) {
        self.model = model;
        if model.features().is_none() {
            self.link = Link::Unsupported;
        }
    }

    fn heard(&mut self, heard: Heard) {
        match heard {
            Heard::Status { battery, charging } => {
                self.battery = battery;
                self.charging = charging;
            }
            Heard::ExtendedStatus { battery, settings } => {
                self.battery = battery;
                self.settings = Some(settings);
                self.link = Link::Ready;
            }
            Heard::NoiseChanged(mode) => self.hold(Setting::Noise(mode)),
            Heard::Acknowledged(setting) => self.hold(setting),
            Heard::Answered(answer) => {
                self.about.retain(|held| held.detail != answer.detail);
                self.about.push(answer);
            }
            Heard::RingStopped => self.ringing = false,
        }
    }

    #[must_use]
    pub(super) fn details_to_ask(&self) -> Vec<Detail> {
        let has_about = self.model.features().is_some_and(|has| has.about);
        if !has_about || self.settings().is_err() {
            return Vec::new();
        }
        let details = Detail::ALL.iter().copied();
        details
            .filter(|detail| !self.details_asked.contains(detail))
            .collect()
    }

    fn hold(&mut self, setting: Setting) {
        if let Some(settings) = &mut self.settings {
            settings.hold(setting);
        }
    }

    fn settings(&self) -> Result<&Settings, Refused> {
        match (self.link, &self.settings) {
            (Link::Unsupported, _) => Err(Refused::UnsupportedModel),
            (_, Some(settings)) => Ok(settings),
            (_, None) => Err(Refused::NotReady),
        }
    }
}

impl Accessory for Buds {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(&[SERVICE], PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Buds {
        Buds {
            product: product.to_string(),
            ..Buds::connecting(Model::known(None, product))
        }
    }

    fn services_read(&mut self, uuids: &[String]) {
        let id = model::id_in_uuids(uuids);
        self.identified(Model::known(id, &self.product));
    }

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.settings = None;
        self.battery = Battery::default();
        self.charging = Charging::default();
        self.ringing = false;
        self.details_asked.clear();
        self.about.clear();
    }

    fn received(&mut self, frame: &Frame) {
        let Some(features) = self.model.features() else {
            return;
        };
        if let Some(heard) = Heard::in_frame(frame, &features) {
            self.heard(heard);
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let details = self.details_to_ask().into_iter();
        details.map(Request::Ask).collect()
    }

    fn ask_no_more(&mut self) {
        self.details_asked = Detail::ALL.to_vec();
    }

    fn control(word: &str) -> Option<Control> {
        Control::from_word(word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.request_to_set(control, value)
    }

    fn ring_request(&self, on: bool) -> Result<Request, Refused> {
        self.settings()?;
        Ok(if on {
            Request::RingStart
        } else {
            Request::RingStop
        })
    }

    fn framed(request: Request) -> Result<Vec<u8>, NeverSent> {
        let frame = request.frame();
        frame.map_err(|never_sent| NeverSent(never_sent.to_string()))
    }

    fn never_sent(frame: &[u8]) -> bool {
        forbidden::frame_never_sent(frame)
    }

    fn sent(&mut self, request: Request) {
        match request {
            Request::Set(setting) => self.hold(setting),
            Request::Ask(detail) => self.details_asked.push(detail),
            Request::RingStart => self.ringing = true,
            Request::RingStop => self.ringing = false,
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
