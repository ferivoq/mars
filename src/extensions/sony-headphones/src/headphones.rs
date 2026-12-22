use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use mars_ext_accessory::Services;
use mars_ext_accessory::Socket;
use mars_ext_accessory::Taken;
use serde_json::Value;
use tokio::time::Instant;

use super::forbidden;
use super::frame::Frame;
use super::frame::Frames;
use super::frame::Kind;
use super::frame::Table;
use super::functions;
use super::functions::Feature;
use super::functions::Functions;
use super::heard::Heard;
use super::readings::Cells;
use super::readings::Named;
use super::readings::Readings;
use super::request::Command;
use super::request::Generation;
use super::request::Query;
use super::request::Request;

mod requests;
mod view;
mod wire;

use wire::Wire;

const SERVICE_V1: &str = "96cc203e-5068-46ad-b32d-e316f5e069ba";
const SERVICE_V2: &str = "956c7b26-d49a-4ba8-b03f-b17d393cb6e2";
const PROFILE_PATH: &str = "/com/marslinux/ext/sony_headphones/profile";
const TOPIC: &str = "headphones";
const EQ_BAND_WORDS: [&str; 10] = [
    "eq_band_1",
    "eq_band_2",
    "eq_band_3",
    "eq_band_4",
    "eq_band_5",
    "eq_band_6",
    "eq_band_7",
    "eq_band_8",
    "eq_band_9",
    "eq_band_10",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Noise,
    AmbientLevel,
    FocusOnVoice,
    Eq,
    EqBand(usize),
    Upscaling,
    AutoPowerOff,
    Switch(Named),
    VoiceGuidance,
    VoiceGuidanceVolume,
    SpeakToChat,
    SpeakToChatSensitivity,
    SpeakToChatTimeout,
    PauseWhenTakenOff,
}

impl Control {
    const PLAIN: [Control; 14] = [
        Control::Noise,
        Control::AmbientLevel,
        Control::FocusOnVoice,
        Control::Eq,
        Control::Upscaling,
        Control::AutoPowerOff,
        Control::Switch(Named::TouchControls),
        Control::Switch(Named::CaptureVoice),
        Control::VoiceGuidance,
        Control::VoiceGuidanceVolume,
        Control::SpeakToChat,
        Control::SpeakToChatSensitivity,
        Control::SpeakToChatTimeout,
        Control::PauseWhenTakenOff,
    ];

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Control> {
        let mut plain = Control::PLAIN.into_iter();
        let band = EQ_BAND_WORDS.iter().position(|held| *held == word);
        plain
            .find(|control| control.word() == word)
            .or(band.map(Control::EqBand))
    }

    fn word(self) -> &'static str {
        match self {
            Control::Noise => "noise",
            Control::AmbientLevel => "ambient_level",
            Control::FocusOnVoice => "focus_on_voice",
            Control::Eq => "eq",
            Control::EqBand(band) => EQ_BAND_WORDS.get(band).copied().unwrap_or("eq_band"),
            Control::Upscaling => "upscaling",
            Control::AutoPowerOff => "auto_power_off",
            Control::Switch(named) => named.word(),
            Control::VoiceGuidance => "voice_guidance",
            Control::VoiceGuidanceVolume => "voice_guidance_volume",
            Control::SpeakToChat => "speak_to_chat",
            Control::SpeakToChatSensitivity => "speak_to_chat_sensitivity",
            Control::SpeakToChatTimeout => "speak_to_chat_timeout",
            Control::PauseWhenTakenOff => "pause_when_taken_off",
        }
    }
}

pub(super) struct Headphones {
    has_a_source: bool,
    generation: Option<Generation>,
    link: Link,
    wire: Wire,
    second_table: Option<bool>,
    functions: Functions,
    readings: Readings,
}

impl Headphones {
    #[must_use]
    pub(super) fn connecting(has_a_source: bool, generation: Option<Generation>) -> Headphones {
        Headphones {
            has_a_source,
            generation,
            link: Link::Trying { retries_made: 0 },
            wire: Wire::default(),
            second_table: None,
            functions: Functions::default(),
            readings: Readings::default(),
        }
    }

    fn has(&self, feature: Feature) -> bool {
        let common = matches!(feature, Feature::Battery(_));
        let reported = self
            .generation
            .is_some_and(|generation| self.functions.has(generation, feature));
        reported && (self.has_a_source || common)
    }

    fn wanted(&self) -> Vec<Query> {
        let (Some(generation), true) = (self.generation, self.wants_a_link()) else {
            return Vec::new();
        };
        let mut wanted = vec![Query::ProtocolInfo];
        let Some(second_table) = self.second_table else {
            return wanted;
        };
        if self.has_a_source {
            wanted.extend([Query::ModelName, Query::Firmware]);
        }
        wanted.push(Query::Functions(Table::One));
        if self.has_a_source && second_table && generation == Generation::V2 {
            wanted.push(Query::Functions(Table::Two));
        }
        let features = Feature::all().into_iter();
        let had = features.filter(|feature| self.has(*feature));
        wanted.extend(had.flat_map(|feature| self.queries_of(generation, feature)));
        wanted
    }

    fn queries_of(&self, generation: Generation, feature: Feature) -> Vec<Query> {
        match feature {
            Feature::Battery(cells) => {
                let gauge = self.functions.gauge(generation, cells);
                gauge.map(Query::Battery).into_iter().collect()
            }
            Feature::About => Vec::new(),
            Feature::Codec => vec![Query::Codec(generation)],
            Feature::Noise => vec![Query::Noise(generation)],
            Feature::Eq => vec![Query::EqOffer(generation), Query::Eq(generation)],
            Feature::Upscaling => vec![Query::Upscaling(generation)],
            Feature::AutoPowerOff if generation == Generation::V1 => {
                vec![Query::AutoPowerOffOffer, Query::AutoPowerOff(generation)]
            }
            Feature::AutoPowerOff => vec![Query::AutoPowerOff(generation)],
            Feature::Switches(slot) => vec![Query::SwitchName(slot), Query::Switch(slot)],
            Feature::VoiceGuidance => vec![Query::VoiceGuidance(generation)],
            Feature::VoiceGuidanceVolume => vec![Query::VoiceGuidanceVolume],
            Feature::SpeakToChat => vec![Query::SpeakToChat, Query::SpeakToChatTuning],
            Feature::PauseWhenTakenOff => vec![Query::PauseWhenTakenOff],
        }
    }

    fn heard(&mut self, heard: Heard) {
        match heard {
            Heard::Protocol { table_two } => self.second_table = Some(table_two),
            Heard::OtherGeneration => self.link = Link::Unsupported,
            Heard::Functions(table, listed) => {
                self.functions.heard(table, listed);
                if self.second_table.is_some() && self.functions.known() {
                    self.link = Link::Ready;
                }
            }
            reading => {
                if feature_of(&reading).is_some_and(|feature| self.has(feature)) {
                    self.readings.hold(reading);
                }
            }
        }
    }
}

fn feature_of(heard: &Heard) -> Option<Feature> {
    match heard {
        Heard::Protocol { .. } | Heard::OtherGeneration | Heard::Functions(..) => None,
        Heard::ModelName(_) | Heard::Firmware(_) => Some(Feature::About),
        Heard::BatterySingle(_) => Some(Feature::Battery(Cells::Single)),
        Heard::BatteryCase(_) => Some(Feature::Battery(Cells::Case)),
        Heard::BatteryPair { .. } => Some(Feature::Battery(Cells::Pair)),
        Heard::Codec(_) => Some(Feature::Codec),
        Heard::Noise(_) => Some(Feature::Noise),
        Heard::EqOffer(_) | Heard::Eq(_) => Some(Feature::Eq),
        Heard::Upscaling(_) => Some(Feature::Upscaling),
        Heard::AutoPowerOffOffer(_) | Heard::AutoPowerOff(_) => Some(Feature::AutoPowerOff),
        Heard::SwitchName(slot, _) | Heard::Switch(slot, _) => Some(Feature::Switches(*slot)),
        Heard::VoiceGuidance(_) => Some(Feature::VoiceGuidance),
        Heard::VoiceGuidanceVolume(_) => Some(Feature::VoiceGuidanceVolume),
        Heard::SpeakToChat(_) | Heard::SpeakToChatTuning { .. } => Some(Feature::SpeakToChat),
        Heard::PauseWhenTakenOff(_) => Some(Feature::PauseWhenTakenOff),
    }
}

fn generation_in(uuids: &[String]) -> Option<Generation> {
    let lists = |service: &str| uuids.iter().any(|uuid| uuid.eq_ignore_ascii_case(service));
    if lists(SERVICE_V2) {
        Some(Generation::V2)
    } else if lists(SERVICE_V1) {
        Some(Generation::V1)
    } else {
        None
    }
}

impl Accessory for Headphones {
    type Transport = Socket<Frames>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(&[SERVICE_V2, SERVICE_V1], PROFILE_PATH);
    const TOPIC: &'static str = TOPIC;

    fn of_product(product: &str) -> Headphones {
        Headphones::connecting(functions::has_a_source(product), None)
    }

    fn services_read(&mut self, uuids: &[String]) {
        self.generation = generation_in(uuids);
        if self.generation.is_none() {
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
        self.wire = Wire::default();
        self.second_table = None;
        self.functions = Functions::default();
        self.readings = Readings::default();
    }

    fn received(&mut self, frame: &Frame) {
        let (Some(generation), true) = (self.generation, self.wants_a_link()) else {
            return;
        };
        match frame.kind {
            Kind::Ack => self.wire.acknowledged(frame.seq),
            Kind::Data(table) => {
                self.wire.heard_data(frame.seq);
                if let Some(heard) = Heard::in_payload(generation, table, &frame.payload) {
                    self.heard(heard);
                }
            }
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let (Some(generation), true) = (self.generation, self.wants_a_link()) else {
            return Vec::new();
        };
        self.wire.requests(generation, &self.wanted())
    }

    fn wake_at(&self) -> Option<Instant> {
        self.wire.wake_at().filter(|_| self.wants_a_link())
    }

    fn woke(&mut self, now: Instant) {
        let unanswered = match self.wire.woke(now) {
            Some(Command::Ask(Query::ProtocolInfo)) => self.second_table.is_none(),
            Some(Command::Ask(Query::Functions(Table::One))) => self.link != Link::Ready,
            _ => false,
        };
        if unanswered {
            self.link_lost(now);
        }
    }

    fn ask_no_more(&mut self) {
        self.wire.give_up();
    }

    fn control(word: &str) -> Option<Control> {
        Control::from_word(word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.request_to_set(control, value)
    }

    fn take_set(&mut self, control: Control, value: &Value) -> Result<Taken<Request>, Refused> {
        self.set_taken(control, value)
    }

    fn framed(request: Request) -> Result<Vec<u8>, NeverSent> {
        let frame = request.frame();
        frame.map_err(|never_sent| NeverSent(never_sent.to_string()))
    }

    fn never_sent(frame: &[u8]) -> bool {
        forbidden::frame_never_sent(frame)
    }

    fn sent(&mut self, request: Request) {
        self.wire.sent(request, Instant::now());
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
