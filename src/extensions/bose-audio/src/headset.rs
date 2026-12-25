use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::SERIAL_PORT_SERVICE;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use serde_json::Value;
use tokio::time::Instant;

use super::allowed;
use super::frame::Address;
use super::frame::Frame;
use super::frame::Frames;
use super::frame::Message;
use super::frame::Operator;
use super::model::Access;
use super::model::Features;
use super::model::Model;
use super::readings::Band;
use super::readings::Readings;
use super::request::Question;
use super::request::Request;
use asking::Asking;
use switching::Switching;

mod asking;
mod requests;
mod status;
mod switching;
mod view;

const PROFILE_PATH: &str = "/com/marslinux/ext/bose_audio/profile";
const TOPIC: &str = "bose";
const CNC_WRITES_AT_MOST: u8 = 3;
const PRODUCT_ID_BYTES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Mode,
    NoiseCancelling,
    CncLevel,
    Anr,
    Eq(Band),
    Multipoint,
    SelfVoice,
    AutoOff,
    Shortcut,
    VoicePrompts,
    Language,
}

impl Control {
    const ALL: [Control; 13] = [
        Control::Mode,
        Control::NoiseCancelling,
        Control::CncLevel,
        Control::Anr,
        Control::Eq(Band::Bass),
        Control::Eq(Band::Mid),
        Control::Eq(Band::Treble),
        Control::Multipoint,
        Control::SelfVoice,
        Control::AutoOff,
        Control::Shortcut,
        Control::VoicePrompts,
        Control::Language,
    ];

    fn word(self) -> &'static str {
        match self {
            Control::Mode => "mode",
            Control::NoiseCancelling => "noise_cancelling",
            Control::CncLevel => "cnc_level",
            Control::Anr => "anr",
            Control::Eq(Band::Bass) => "eq_bass",
            Control::Eq(Band::Mid) => "eq_mid",
            Control::Eq(Band::Treble) => "eq_treble",
            Control::Multipoint => "multipoint",
            Control::SelfVoice => "self_voice",
            Control::AutoOff => "auto_off",
            Control::Shortcut => "shortcut",
            Control::VoicePrompts => "voice_prompts",
            Control::Language => "language",
        }
    }

    fn access(self, has: &Features) -> Access {
        match self {
            Control::Mode => has.modes,
            Control::NoiseCancelling | Control::CncLevel => has.cnc,
            Control::Anr => has.anr,
            Control::Eq(_) => has.eq,
            Control::Multipoint => has.multipoint,
            Control::SelfVoice => has.self_voice,
            Control::AutoOff => has.auto_off,
            Control::Shortcut => has.shortcut,
            Control::VoicePrompts | Control::Language => has.prompts,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Refusal {
    control: Control,
    code: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Converging {
    step: u8,
    on: bool,
    writes_made: u8,
    answered: bool,
}

pub(super) struct Headset {
    model: Model,
    link: Link,
    asking: Asking,
    heard: Readings,
    sets_out: Vec<(Address, Control)>,
    refused: Option<Refusal>,
    converging: Option<Converging>,
    switching: Option<Switching>,
}

impl Headset {
    #[must_use]
    pub(super) fn connecting(model: Model) -> Headset {
        Headset {
            model,
            link: Link::Trying { retries_made: 0 },
            asking: Asking::default(),
            heard: Readings::default(),
            sets_out: Vec::new(),
            refused: None,
            converging: None,
            switching: None,
        }
    }

    fn access(&self, control: Control) -> Access {
        let features = self.model.features();
        features.map_or(Access::No, |has| control.access(&has))
    }

    fn plan(&self) -> Vec<Question> {
        let mut plan = vec![Question::Version, Question::Product];
        if let Some(has) = self.model.features() {
            plan.extend(has.questions());
        }
        plan
    }

    fn heard_frame(&mut self, frame: &Frame) {
        let answered = self.asking.heard(frame);
        match frame.operator {
            Operator::Status => self.reported(frame),
            Operator::Error => self.errored(frame),
            Operator::Result | Operator::Processing => self.acted(frame),
            Operator::Set | Operator::Get | Operator::SetGet | Operator::Start => {}
        }
        if answered == Some(Question::Mode) {
            self.mode_read();
        }
        self.ready_if_worth_showing();
    }

    fn ready_if_worth_showing(&mut self) {
        let worth_showing = self.asking.is_past(Question::Battery);
        if worth_showing && matches!(self.link, Link::Trying { .. }) {
            self.link = Link::Ready;
        }
    }

    fn reported(&mut self, frame: &Frame) {
        if frame.address == Address::PRODUCT {
            self.identified(&frame.payload);
        }
        self.heard.take(frame.address, &frame.payload);
        self.sets_out.retain(|(out, _)| *out != frame.address);
        if frame.address == Address::CNC {
            self.cnc_reported();
        }
    }

    fn identified(&mut self, product: &[u8]) {
        let id = product.first_chunk::<PRODUCT_ID_BYTES>().copied();
        let told = id.and_then(|id| Model::of_product_id(u16::from_be_bytes(id)));
        if let Some(model) = told {
            self.model = model;
        }
    }

    fn cnc_reported(&mut self) {
        let Some(mut converging) = self.converging else {
            return;
        };
        let held = self.heard.cnc;
        let reached =
            held.is_some_and(|cnc| cnc.step == converging.step && cnc.on == converging.on);
        converging.answered = true;
        let done = reached || converging.writes_made >= CNC_WRITES_AT_MOST;
        self.converging = (!done).then_some(converging);
    }

    fn errored(&mut self, frame: &Frame) {
        let mut sets_out = self.sets_out.iter();
        let Some(at) = sets_out.position(|(out, _)| *out == frame.address) else {
            return;
        };
        let (_, control) = self.sets_out.remove(at);
        let code = frame.payload.first().copied();
        let word = control.word();
        log::info!("a set of {word} was answered with error {code:?}");
        self.refused = Some(Refusal { control, code });
        if frame.address == Address::CNC {
            self.converging = None;
        }
        if frame.address == Address::CURRENT_MODE {
            self.not_switching();
        }
    }

    fn cnc_write_owed(&self) -> Option<Request> {
        let converging = self.converging.filter(|converging| converging.answered)?;
        Some(Request::Cnc {
            step: converging.step,
            on: converging.on,
        })
    }

    fn control_of(&self, request: Request) -> Option<Control> {
        let (cnc, prompts) = (self.heard.cnc, self.heard.prompts);
        Some(match request {
            Request::Ask(_) => return None,
            Request::SwitchMode(_) => Control::Mode,
            Request::Cnc { on, .. } if cnc.is_some_and(|held| held.on != on) => {
                Control::NoiseCancelling
            }
            Request::Cnc { .. } => Control::CncLevel,
            Request::Anr(_) => Control::Anr,
            Request::Eq { band, .. } => Control::Eq(band),
            Request::Multipoint(_) => Control::Multipoint,
            Request::SelfVoice(_) => Control::SelfVoice,
            Request::AutoOff(_) => Control::AutoOff,
            Request::Shortcut { .. } => Control::Shortcut,
            Request::Prompts { on, .. } if prompts.is_some_and(|held| held.on != on) => {
                Control::VoicePrompts
            }
            Request::Prompts { .. } => Control::Language,
        })
    }

    fn converge_on(&mut self, step: u8, on: bool) {
        let writes_made = match self.converging {
            Some(same) if same.step == step && same.on == on => same.writes_made + 1,
            Some(_) | None => 1,
        };
        self.converging = Some(Converging {
            step,
            on,
            writes_made,
            answered: false,
        });
    }
}

impl Accessory for Headset {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(&[SERIAL_PORT_SERVICE], PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Headset {
        Headset::connecting(Model::of_product(product))
    }

    fn services_read(&mut self, _uuids: &[String]) {
        if self.model.features().is_none() {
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
        self.asking = Asking::default();
        self.heard = Readings::default();
        self.sets_out.clear();
        self.refused = None;
        self.converging = None;
        self.switching = None;
    }

    fn received(&mut self, message: &Message) {
        if !self.wants_a_link() {
            return;
        }
        match message {
            Message::Frame(frame) => self.heard_frame(frame),
            Message::NotBmap => {
                self.forget_the_link();
                self.link = Link::Unsupported;
            }
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        if !self.wants_a_link() {
            return Vec::new();
        }
        let question = || self.asking.next(&self.plan()).map(Request::Ask);
        let owed = self.cnc_write_owed().or_else(question);
        owed.into_iter().collect()
    }

    fn wake_at(&self) -> Option<Instant> {
        let wanted = self.wants_a_link().then(|| self.asking.wake_at());
        wanted.flatten()
    }

    fn woke(&mut self, now: Instant) {
        self.asking.woke(now);
        if self.asking.is_silent() {
            log::info!("the first question was asked twice and never answered: the link ends");
            self.link_lost(now);
        }
        self.ready_if_worth_showing();
    }

    fn ask_no_more(&mut self) {
        self.asking.give_up();
        self.converging = None;
        self.switching = None;
    }

    fn control(word: &str) -> Option<Control> {
        let mut controls = Control::ALL.into_iter();
        controls.find(|control| control.word() == word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.request_to_set(control, value)
    }

    fn framed(request: Request) -> Result<Vec<u8>, NeverSent> {
        let frame = request.frame();
        frame.map_err(|never_sent| NeverSent(never_sent.to_string()))
    }

    fn never_sent(frame: &[u8]) -> bool {
        allowed::frame_never_sent(frame)
    }

    fn sent(&mut self, request: Request) {
        let now = Instant::now();
        if let Request::Ask(question) = request {
            self.asking.sent(question, now);
            return;
        }
        let Some(control) = self.control_of(request) else {
            return;
        };
        let address = request.address();
        self.refused = self.refused.filter(|refusal| refusal.control != control);
        self.sets_out.retain(|(out, _)| *out != address);
        self.sets_out.push((address, control));
        if let Request::Cnc { step, on } = request {
            self.converge_on(step, on);
        }
        if let Request::SwitchMode(index) = request {
            self.switching_to(index, now);
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
