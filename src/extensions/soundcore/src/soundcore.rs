use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use serde_json::Value;
use tokio::time::Instant;

use self::question::StateQuestion;
use super::battery::Battery;
use super::forbidden;
use super::frame::Frame;
use super::frame::Frames;
use super::message::Heard;
use super::message::Request;
use super::model;
use super::model::Features;
use super::state_layout::About;
use super::state_layout::Settings;
use super::switch::Switch;

mod question;
mod requests;
mod view;

const PROFILE_PATH: &str = "/com/marslinux/ext/soundcore/profile";
const TOPIC: &str = "soundcore";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Noise,
    AncScene,
    AncLevel,
    Equalizer,
    Switch(Switch),
}

impl Control {
    const NOT_SWITCHES: [Control; 4] = [
        Control::Noise,
        Control::AncScene,
        Control::AncLevel,
        Control::Equalizer,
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
            Control::AncScene => "anc_scene",
            Control::AncLevel => "anc_level",
            Control::Equalizer => "eq",
            Control::Switch(switch) => switch.word(),
        }
    }
}

pub(super) struct Soundcore {
    product: String,
    features: Option<Features>,
    link: Link,
    question: StateQuestion,
    battery: Battery,
    about: About,
    settings: Option<Settings>,
}

impl Soundcore {
    #[must_use]
    pub(super) fn connecting(features: Option<Features>) -> Soundcore {
        Soundcore {
            product: String::new(),
            features,
            link: Link::Trying { retries_made: 0 },
            question: StateQuestion::default(),
            battery: Battery::default(),
            about: About::default(),
            settings: None,
        }
    }

    fn heard(&mut self, heard: Heard) {
        match heard {
            Heard::State(reported) => {
                if let Some(reported) = reported {
                    let reported = *reported;
                    self.battery = reported.battery;
                    self.about = reported.about;
                    self.settings = reported.settings;
                }
                self.question.close();
                self.link = Link::Ready;
            }
            Heard::Tws(tws) => self.battery.tws = Some(tws),
            Heard::Level(level) => self.battery.single.level = Some(level),
            Heard::PairLevels { left, right, case } => {
                self.battery.left.level = Some(left);
                self.battery.right.level = Some(right);
                self.battery.case = case.or(self.battery.case);
            }
            Heard::Charging(charging) => self.battery.single.charging = charging,
            Heard::PairCharging { left, right } => {
                self.battery.left.charging = left;
                self.battery.right.charging = right;
            }
            Heard::SoundModes(modes) => {
                if let Some(settings) = &mut self.settings {
                    settings.modes = modes;
                }
            }
        }
    }

    fn hold(&mut self, request: Request) {
        let Some(settings) = &mut self.settings else {
            return;
        };
        match request {
            Request::AskState => {}
            Request::SetSoundModes(modes) => settings.modes = modes,
            Request::SetEqualizer(preset) => settings.equalizer = Some(preset.id),
            Request::SetFlag(flag, on) => settings.hold_flag(flag, on),
        }
    }
}

impl Accessory for Soundcore {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(model::SERVICES, PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Soundcore {
        Soundcore {
            product: product.to_string(),
            ..Soundcore::connecting(None)
        }
    }

    fn services_read(&mut self, uuids: &[String]) {
        self.features = Features::known(uuids, &self.product);
        if self.features.is_none() {
            self.link = Link::Unsupported;
        }
    }

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.question = StateQuestion::default();
        self.battery = Battery::default();
        self.about = About::default();
        self.settings = None;
    }

    fn received(&mut self, frame: &Frame) {
        let Some(features) = self.features else {
            return;
        };
        if let Some(heard) = Heard::in_frame(frame, &features) {
            self.heard(heard);
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        if self.features.is_some() && self.question.is_owed() {
            vec![Request::AskState]
        } else {
            Vec::new()
        }
    }

    fn wake_at(&self) -> Option<Instant> {
        self.question.answer_by()
    }

    fn woke(&mut self, now: Instant) {
        if self.question.given_up_at(now) {
            log::info!("the accessory gave no answer to the question for its state");
            self.link_lost(now);
        }
    }

    fn ask_no_more(&mut self) {
        self.question.not_taken(Instant::now());
    }

    fn control(word: &str) -> Option<Control> {
        Control::from_word(word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.request_to_set(control, value)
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
            Request::AskState => self.question.written(Instant::now()),
            Request::SetSoundModes(_) | Request::SetEqualizer(_) | Request::SetFlag(..) => {
                self.hold(request);
            }
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
