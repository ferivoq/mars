use std::time::Duration;

use thiserror::Error;
use tokio::time::Instant;

use super::about::Answer;
use super::about::Detail;
use super::frame::Frame;
use super::message::Battery;
use super::message::Charging;
use super::message::Heard;
use super::message::Request;
use super::model::Model;
use super::settings::Setting;
use super::settings::Settings;
use super::settings::Side;
use super::switch::Switch;

mod requests;
mod view;

const RETRIES_AT_MOST: u32 = 3;
const FIRST_RETRY_AFTER: Duration = Duration::from_secs(3);
const RETRY_WAIT_GROWTH: u32 = 2;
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

#[derive(Debug, Error, PartialEq, Eq)]
pub(super) enum Refused {
    #[error("the earbuds aren't ready")]
    NotReady,
    #[error("this model isn't supported")]
    UnsupportedModel,
    #[error("this model has no {0}")]
    NotOnThisModel(&'static str),
    #[error("the earbuds haven't reported their {0}")]
    NotReported(&'static str),
    #[error("{control} takes {takes}")]
    BadValue {
        control: &'static str,
        takes: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Retry {
    Begun,
    NotNeeded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Link {
    Trying {
        retries_made: u32,
    },
    Waiting {
        retries_made: u32,
        retry_at: Instant,
    },
    Disconnected,
    Ready(Settings),
    Failed,
    Unsupported,
}

impl Link {
    fn word(self) -> &'static str {
        match self {
            Link::Trying { .. } | Link::Waiting { .. } => "connecting",
            Link::Ready(_) => "ready",
            Link::Disconnected | Link::Failed => "failed",
            Link::Unsupported => "unsupported",
        }
    }
}

pub(super) struct Buds {
    model: Model,
    link: Link,
    battery: Battery,
    charging: Charging,
    ringing: bool,
    details_asked: Vec<Detail>,
    about: Vec<Answer>,
}

impl Buds {
    #[must_use]
    pub(super) fn connecting(model: Model) -> Buds {
        Buds::with_link(model, Link::Trying { retries_made: 0 })
    }

    fn with_link(model: Model, link: Link) -> Buds {
        Buds {
            model,
            link,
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

    #[must_use]
    pub(super) fn wants_a_link(&self) -> bool {
        matches!(self.link, Link::Trying { .. } | Link::Ready(_))
    }

    pub(super) fn keep_arriving_socket(&mut self) -> bool {
        match self.link {
            Link::Waiting { retries_made, .. } => {
                self.link = Link::Trying { retries_made };
                true
            }
            Link::Disconnected => {
                self.link = Link::Trying { retries_made: 0 };
                true
            }
            Link::Trying { .. } | Link::Ready(_) => true,
            Link::Failed | Link::Unsupported => false,
        }
    }

    pub(super) fn received(&mut self, frame: &Frame) {
        let Some(features) = self.model.features() else {
            return;
        };
        if let Some(heard) = Heard::in_frame(frame, &features) {
            self.heard(heard);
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
                self.link = Link::Ready(settings);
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

    pub(super) fn ask_no_more_details(&mut self) {
        self.details_asked = Detail::ALL.to_vec();
    }

    pub(super) fn sent(&mut self, request: Request) {
        match request {
            Request::Set(setting) => self.hold(setting),
            Request::Ask(detail) => self.details_asked.push(detail),
            Request::RingStart => self.ringing = true,
            Request::RingStop => self.ringing = false,
        }
    }

    fn hold(&mut self, setting: Setting) {
        if let Link::Ready(settings) = &mut self.link {
            settings.hold(setting);
        }
    }

    #[must_use]
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        match self.link {
            Link::Waiting { retry_at, .. } => Some(retry_at),
            Link::Trying { .. }
            | Link::Disconnected
            | Link::Ready(_)
            | Link::Failed
            | Link::Unsupported => None,
        }
    }

    pub(super) fn link_lost(&mut self, now: Instant) {
        let retries_made = match self.link {
            Link::Trying { retries_made } => retries_made,
            Link::Ready(_) => 0,
            Link::Waiting { .. } | Link::Disconnected | Link::Failed | Link::Unsupported => return,
        };
        let link = if retries_made < RETRIES_AT_MOST {
            let wait = FIRST_RETRY_AFTER * RETRY_WAIT_GROWTH.pow(retries_made);
            Link::Waiting {
                retries_made,
                retry_at: now + wait,
            }
        } else {
            Link::Failed
        };
        *self = Buds::with_link(self.model, link);
    }

    pub(super) fn disconnected(&mut self) {
        match self.link {
            Link::Trying { .. } | Link::Waiting { .. } | Link::Ready(_) => {
                *self = Buds::with_link(self.model, Link::Disconnected);
            }
            Link::Disconnected | Link::Failed | Link::Unsupported => {}
        }
    }

    pub(super) fn begin_retry_if_due(&mut self, now: Instant) -> bool {
        let Link::Waiting {
            retries_made,
            retry_at,
        } = self.link
        else {
            return false;
        };
        if now < retry_at {
            return false;
        }
        self.link = Link::Trying {
            retries_made: retries_made + 1,
        };
        true
    }

    pub(super) fn retry(&mut self) -> Result<Retry, Refused> {
        match self.link {
            Link::Disconnected | Link::Failed => {
                self.link = Link::Trying { retries_made: 0 };
                Ok(Retry::Begun)
            }
            Link::Trying { .. } | Link::Waiting { .. } | Link::Ready(_) => Ok(Retry::NotNeeded),
            Link::Unsupported => Err(Refused::UnsupportedModel),
        }
    }

    fn settings(&self) -> Result<&Settings, Refused> {
        match &self.link {
            Link::Ready(settings) => Ok(settings),
            Link::Unsupported => Err(Refused::UnsupportedModel),
            Link::Trying { .. } | Link::Waiting { .. } | Link::Disconnected | Link::Failed => {
                Err(Refused::NotReady)
            }
        }
    }
}

#[cfg(test)]
mod tests;
