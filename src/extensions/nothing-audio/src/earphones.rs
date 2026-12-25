use mars_ext_accessory::Accessory;
use mars_ext_accessory::Battery;
use mars_ext_accessory::Cell;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use mars_ext_accessory::Taken;
use serde_json::Value;
use tokio::time::Instant;

use super::allowed;
use super::frame::Frame;
use super::frame::Frames;
use super::message::Charge;
use super::message::Heard;
use super::message::HeldPreset;
use super::message::Numbered;
use super::message::Part;
use super::message::Query;
use super::message::Request;
use super::message::Setting;
use super::message::Side;
use super::model::Features;
use super::model::Model;
use super::model::RingForm;
use super::noise::NoiseMode;
use super::noise::Strength;

mod requests;
mod sets;
mod view;
mod waits;

use sets::Sets;
use waits::Waits;

const SERVICE: &str = "aeac4a03-dff5-498f-843a-34487cf133eb";
const PROFILE_PATH: &str = "/com/marslinux/ext/nothing_audio/profile";
const TOPIC: &str = "earphones";
const ASKED_BEFORE_ANYTHING_IS_HEARD: [Query; 2] = [Query::DeviceInfo, Query::Battery];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Noise,
    AncStrength,
    LowLatency,
    InEar,
    Bass,
    BassLevel,
    Equalizer,
    Ring(Side),
}

impl Control {
    pub(super) const ALL: [Control; 9] = [
        Control::Noise,
        Control::AncStrength,
        Control::LowLatency,
        Control::InEar,
        Control::Bass,
        Control::BassLevel,
        Control::Equalizer,
        Control::Ring(Side::Left),
        Control::Ring(Side::Right),
    ];

    pub(super) fn word(self) -> &'static str {
        match self {
            Control::Noise => "noise",
            Control::AncStrength => "anc_strength",
            Control::LowLatency => "low_latency",
            Control::InEar => "in_ear",
            Control::Bass => "bass",
            Control::BassLevel => "bass_level",
            Control::Equalizer => "eq",
            Control::Ring(Side::Left) => "ring_left",
            Control::Ring(Side::Right) => "ring_right",
        }
    }
}

fn battery_of(cells: Vec<(Part, Charge)>) -> Battery {
    let mut battery = Battery::default();
    for (part, charge) in cells {
        let place = match part {
            Part::Left => &mut battery.left,
            Part::Right => &mut battery.right,
            Part::Case => &mut battery.case,
            Part::Single => &mut battery.single,
        };
        *place = Some(Cell {
            level: charge.percent,
            charging: charge.charging,
        });
    }
    battery
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bass {
    on: bool,
    level: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ringing {
    whole: bool,
    left: bool,
    right: bool,
}

#[derive(Debug, Default)]
struct Reported {
    heard_anything: bool,
    asked: Vec<Query>,
    waits: Waits,
    sets: Sets,
    battery: Battery,
    noise: Option<NoiseMode>,
    last_strength: Option<Strength>,
    low_latency: Option<bool>,
    in_ear: Option<bool>,
    preset: Option<HeldPreset>,
    bass: Option<Bass>,
    firmware: Option<String>,
    ringing: Ringing,
}

pub(super) struct Earphones {
    model: Model,
    link: Link,
    reported: Reported,
}

impl Earphones {
    #[must_use]
    pub(super) fn connecting(model: Model) -> Earphones {
        Earphones {
            model,
            link: Link::Trying { retries_made: 0 },
            reported: Reported::default(),
        }
    }

    fn has(&self) -> Features {
        self.model.features()
    }

    fn queries(&self) -> Vec<Query> {
        let has = self.has();
        let wanted = [
            (Query::DeviceInfo, true),
            (Query::Battery, true),
            (Query::Ring, has.ring.is_some()),
            (Query::Noise, has.noise.is_some()),
            (Query::LowLatency, has.low_latency),
            (Query::InEar, has.in_ear),
            (Query::Preset, !has.presets.is_empty()),
            (Query::Bass, has.bass),
            (Query::Firmware, self.model != Model::Unknown),
        ];
        let wanted = wanted.into_iter().filter(|(_, wanted)| *wanted);
        wanted.map(|(query, _)| query).collect()
    }

    fn ask_again(&mut self, query: Query) {
        self.reported.asked.retain(|asked| *asked != query);
    }

    fn heard(&mut self, heard: Heard) {
        let has = self.has();
        match heard {
            Heard::Battery(cells) => {
                self.reported.battery = battery_of(cells);
                self.reported.waits = Waits::default();
                self.link = Link::Ready;
            }
            Heard::Ring(parts) if has.ring.is_some() => self.hold_ringing(&parts),
            Heard::Noise { mode, strength } if has.noise.is_some() => {
                self.hold_noise(mode);
                if let Some(strength) = strength {
                    self.reported.last_strength = Some(strength);
                }
            }
            Heard::LowLatency(on) if has.low_latency => self.reported.low_latency = Some(on),
            Heard::InEar(on) if has.in_ear => self.reported.in_ear = Some(on),
            Heard::Preset(preset) if !has.presets.is_empty() => {
                self.reported.preset = Some(preset);
            }
            Heard::Bass { on, level } if has.bass => self.reported.bass = Some(Bass { on, level }),
            Heard::Firmware(version) => self.reported.firmware = Some(version),
            Heard::DeviceInfo
            | Heard::Ring(_)
            | Heard::Noise { .. }
            | Heard::LowLatency(_)
            | Heard::InEar(_)
            | Heard::Preset(_)
            | Heard::Bass { .. } => {}
        }
    }

    fn hold_ringing(&mut self, parts: &[(Part, bool)]) {
        let single_is_whole = self.has().ring == Some(RingForm::Whole);
        let ringing = &mut self.reported.ringing;
        for &(part, on) in parts {
            let place = match part {
                Part::Single if single_is_whole => &mut ringing.whole,
                Part::Left | Part::Single => &mut ringing.left,
                Part::Right => &mut ringing.right,
                Part::Case => continue,
            };
            *place = on;
        }
    }

    fn rang(&mut self, side: Option<Side>, on: bool) {
        let ringing = &mut self.reported.ringing;
        match side {
            None => ringing.whole = on,
            Some(Side::Left) => ringing.left = on,
            Some(Side::Right) => ringing.right = on,
        }
        self.ask_again(Query::Ring);
    }

    fn hold_noise(&mut self, mode: NoiseMode) {
        self.reported.noise = Some(mode);
        if let NoiseMode::Cancelling(strength) = mode {
            self.reported.last_strength = Some(strength);
        }
    }

    fn held_once_sent(&mut self, setting: Setting) {
        match setting {
            Setting::Noise(mode) => self.hold_noise(mode),
            Setting::LowLatency(on) => self.reported.low_latency = Some(on),
            Setting::InEar(_) | Setting::Preset(_) | Setting::Bass { .. } => {}
        }
    }
}

impl Accessory for Earphones {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Numbered;

    const LINKED_BY: Services = Services::named(&[SERVICE], PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Earphones {
        Earphones::connecting(Model::of_product(product))
    }

    fn services_read(&mut self, uuids: &[String]) {
        let lists_the_service = uuids.iter().any(|uuid| uuid.eq_ignore_ascii_case(SERVICE));
        if !uuids.is_empty() && !lists_the_service {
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
        self.reported = Reported::default();
    }

    fn received(&mut self, frame: &Frame) {
        self.reported.heard_anything = true;
        self.reported.sets.heard(frame);
        if let Some(heard) = Heard::in_frame(frame) {
            self.heard(heard);
        }
    }

    fn to_ask(&self) -> Vec<Numbered> {
        if !self.wants_a_link() {
            return Vec::new();
        }
        let wanted = if self.reported.heard_anything {
            self.queries()
        } else {
            ASKED_BEFORE_ANYTHING_IS_HEARD.to_vec()
        };
        let not_asked = wanted
            .into_iter()
            .filter(|query| !self.reported.asked.contains(query));
        let held = self.reported.sets.next_held();
        let requests = held.into_iter().chain(not_asked.map(Request::Ask));
        self.reported.sets.numbered(requests)
    }

    fn wake_at(&self) -> Option<Instant> {
        self.next_wait()
    }

    fn woke(&mut self, now: Instant) {
        self.waited_until(now);
    }

    fn ask_no_more(&mut self) {
        self.reported.asked = self.queries();
        self.reported.sets.let_go_of_all();
        self.expect_ready(Instant::now());
    }

    fn control(word: &str) -> Option<Control> {
        Control::ALL
            .into_iter()
            .find(|control| control.word() == word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Numbered, Refused> {
        let request = self.request_to_set(control, value)?;
        Ok(self.reported.sets.next(request))
    }

    fn take_set(&mut self, control: Control, value: &Value) -> Result<Taken<Numbered>, Refused> {
        self.set_taken(control, value)
    }

    fn ring_request(&self, on: bool) -> Result<Numbered, Refused> {
        self.whole_ring(on)
    }

    fn framed(numbered: Numbered) -> Result<Vec<u8>, NeverSent> {
        let frame = numbered.request.frame(numbered.fsn);
        frame.map_err(|never_sent| NeverSent(never_sent.to_string()))
    }

    fn never_sent(frame: &[u8]) -> bool {
        allowed::frame_never_sent(frame)
    }

    fn sent(&mut self, numbered: Numbered) {
        let now = Instant::now();
        self.reported.sets.sent(numbered, now);
        match numbered.request {
            Request::Ask(query) => self.asked(query, now),
            Request::Set(setting) => {
                self.held_once_sent(setting);
                self.ask_again(setting.read_back_with());
            }
            Request::Ring { side, on } => self.rang(side, on),
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
