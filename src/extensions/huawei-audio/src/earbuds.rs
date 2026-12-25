use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::SERIAL_PORT_SERVICE;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use serde_json::Value;
use tokio::time::Instant;

use super::about::About;
use super::battery::Battery;
use super::forbidden;
use super::frame::Frame;
use super::frame::Frames;
use super::frame::Id;
use super::gesture::Gesture;
use super::gesture::Side;
use super::heard::Heard;
use super::heard::Outcome;
use super::ids;
use super::model::Features;
use super::request::Read;
use super::request::Request;
use super::request::Setting;
use super::switch::Switch;

use asking::ANSWER_WITHIN;
use asking::Asking;
use held::EqualizerHeld;
use held::GestureHeld;
use held::Held;

mod asking;
mod held;
mod requests;
mod view;

const PROFILE_PATH: &str = "/com/marslinux/ext/huawei_audio/profile";
const TOPIC: &str = "earbuds";
const CONTROLS: [(Control, &str); 16] = [
    (Control::Noise, "noise"),
    (Control::AncLevel, "anc_level"),
    (Control::AwarenessLevel, "awareness_level"),
    (Control::Equalizer, "eq"),
    (
        Control::Gesture(Gesture::DoubleTap, Side::Left),
        "double_tap_left",
    ),
    (
        Control::Gesture(Gesture::DoubleTap, Side::Right),
        "double_tap_right",
    ),
    (
        Control::Gesture(Gesture::TripleTap, Side::Left),
        "triple_tap_left",
    ),
    (
        Control::Gesture(Gesture::TripleTap, Side::Right),
        "triple_tap_right",
    ),
    (
        Control::Gesture(Gesture::LongTap, Side::Left),
        "long_tap_left",
    ),
    (
        Control::Gesture(Gesture::LongTap, Side::Right),
        "long_tap_right",
    ),
    (
        Control::Gesture(Gesture::NoiseCycle, Side::Left),
        "noise_cycle_left",
    ),
    (
        Control::Gesture(Gesture::NoiseCycle, Side::Right),
        "noise_cycle_right",
    ),
    (Control::Gesture(Gesture::Swipe, Side::Both), "swipe"),
    (Control::Switch(Switch::AutoPause), "auto_pause"),
    (Control::Switch(Switch::LowLatency), "low_latency"),
    (Control::Switch(Switch::SoundQuality), "sound_quality"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Noise,
    AncLevel,
    AwarenessLevel,
    Equalizer,
    Gesture(Gesture, Side),
    Switch(Switch),
}

impl Control {
    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Control> {
        let mut controls = CONTROLS.into_iter();
        let (control, _) = controls.find(|(_, listed)| *listed == word)?;
        Some(control)
    }

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        let mut controls = CONTROLS.into_iter();
        let listed = controls.find(|(control, _)| *control == self);
        listed.map_or("", |(_, word)| word)
    }
}

struct Pending {
    setting: Setting,
    before: Held,
    read_back_asked: bool,
}

pub(super) struct Earbuds {
    features: Features,
    link: Link,
    battery: Option<Battery>,
    about: About,
    held: Held,
    asking: Asking,
    pending: Vec<Pending>,
    refused: Option<(Control, Outcome)>,
}

impl Earbuds {
    #[must_use]
    pub(super) fn connecting(features: Features) -> Earbuds {
        Earbuds {
            features,
            link: Link::Trying { retries_made: 0 },
            battery: None,
            about: About::default(),
            held: Held::default(),
            asking: Asking::starting(features.quiet_time.is_some()),
            pending: Vec::new(),
            refused: None,
        }
    }

    fn time_the_quiet(&mut self, now: Instant) {
        if let Some(quiet_time) = self.features.quiet_time {
            self.asking.keep_quiet_until(now + quiet_time);
        }
    }

    fn heard(&mut self, heard: Heard) {
        let features = self.features;
        match heard {
            Heard::Battery(battery) => {
                self.battery = Some(battery);
                self.link = Link::Ready;
            }
            Heard::About(about) => self.about = about,
            Heard::Noise { mode, level } if features.noise.is_some() => {
                self.held.noise_heard(mode, level);
            }
            Heard::NoiseModeChanged if features.noise.is_some() => self.asking.owe(Read::Noise),
            Heard::Switch(switch, on) if features.switches.contains(&switch) => {
                self.held.switch_heard(switch, on);
            }
            Heard::Equalizer { held, offered } if features.presets.is_some() => {
                self.held.equalizer = Some(EqualizerHeld {
                    preset: held,
                    offered,
                });
            }
            Heard::Gesture {
                gesture,
                left,
                right,
                offered,
            } if features.sides_of(gesture).is_some() => {
                let held = GestureHeld {
                    left,
                    right,
                    offered,
                };
                self.held.gesture_heard(gesture, held);
            }
            Heard::Answered { write, outcome } => self.answered(write, outcome),
            Heard::Noise { .. }
            | Heard::NoiseModeChanged
            | Heard::Switch(..)
            | Heard::Equalizer { .. }
            | Heard::Gesture { .. } => {}
        }
    }

    fn answered(&mut self, write: Id, outcome: Outcome) {
        let mut pending = self.pending.iter();
        let Some(oldest) = pending.position(|pending| pending.setting.write_id() == write) else {
            return;
        };
        let Pending {
            setting, before, ..
        } = self.pending.remove(oldest);
        if outcome == Outcome::Done {
            self.held.hold(setting);
        } else {
            self.held.put_back(setting, &before);
            for later in &mut self.pending {
                later.before.put_back(setting, &before);
            }
            self.refused = Some((requests::control_of(setting), outcome));
        }
        let read = setting.read_back();
        let still_out = self.pending.iter().map(|pending| pending.setting);
        let still_out: Vec<Setting> = still_out
            .filter(|later| later.read_back() == read)
            .collect();
        if still_out.is_empty() {
            let wait = setting.settles_in();
            self.asking.owe_after(read, wait, Instant::now());
        }
        for later in still_out {
            self.held.hold(later);
        }
    }

    fn set_sent(&mut self, setting: Setting) {
        let before = self.held.clone();
        self.pending.push(Pending {
            setting,
            before,
            read_back_asked: false,
        });
        self.held.hold(setting);
        self.refused = None;
        let read = setting.read_back();
        self.asking.owe_after(read, ANSWER_WITHIN, Instant::now());
    }

    fn read_sent(&mut self, read: Read) {
        self.asking.sent(read, Instant::now());
        let pending = self.pending.iter_mut();
        for write in pending.filter(|pending| pending.setting.read_back() == read) {
            write.read_back_asked = true;
        }
    }

    fn wait_over(&mut self, read: Option<Read>) {
        let Some(read) = read else {
            return;
        };
        self.pending
            .retain(|pending| !pending.read_back_asked || pending.setting.read_back() != read);
    }
}

impl Accessory for Earbuds {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(&[SERIAL_PORT_SERVICE], PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Earbuds {
        Earbuds::connecting(Features::of_product(product))
    }

    fn services_read(&mut self, uuids: &[String]) {
        let mut uuids = uuids.iter();
        if !uuids.any(|uuid| uuid.eq_ignore_ascii_case(SERIAL_PORT_SERVICE)) {
            self.link = Link::Unsupported;
        }
    }

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn followed(&mut self, now: Instant) {
        self.time_the_quiet(now);
    }

    fn forget_the_link(&mut self) {
        self.battery = None;
        self.about = About::default();
        self.held = Held::default();
        self.asking = Asking::starting(self.features.quiet_time.is_some());
        self.pending.clear();
        self.refused = None;
    }

    fn received(&mut self, frame: &Frame) {
        let heard = Heard::in_frame(frame, self.features.single_battery);
        let battery_answer_without_figures = frame.id == ids::BATTERY_READ && heard.is_none();
        if !battery_answer_without_figures {
            let answered = self.asking.heard(frame.id);
            self.wait_over(answered);
        }
        if let Some(heard) = heard {
            self.heard(heard);
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let next = self.asking.next(&self.features.reads());
        next.map(Request::Read).into_iter().collect()
    }

    fn wake_at(&self) -> Option<Instant> {
        self.asking.wake_at()
    }

    fn woke(&mut self, now: Instant) {
        let unanswered = self.asking.woke(now);
        self.wait_over(unanswered);
        if unanswered == Some(Read::Battery) && self.link != Link::Ready {
            self.link_lost(now);
        }
    }

    fn ask_no_more(&mut self) {
        self.asking.give_up();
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
            Request::Read(read) => self.read_sent(read),
            Request::Set(setting) => self.set_sent(setting),
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
