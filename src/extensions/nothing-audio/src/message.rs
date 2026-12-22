use super::allowed;
use super::allowed::NeverSent;
use super::frame;
use super::frame::Frame;
use super::noise::NoiseMode;
use super::noise::Strength;

mod parse;

const REQUEST_BIT: u16 = 0x8000;
const PUSHED_BATTERY: u16 = 0xe001;
const PUSHED_NOISE: u16 = 0xe003;

const SINGLE_BATTERY: u8 = 0x06;
const CASE: u8 = 0x04;
const LATENCY_NEVER_SET: u8 = 0x00;
const DIRAC_AS_EAR_WEB_SENDS_IT: u8 = 0;
const OTHER_PRESET: (&str, &str) = ("other", "Other");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
}

impl Side {
    fn wire(self) -> u8 {
        match self {
            Side::Left => allowed::LEFT,
            Side::Right => allowed::RIGHT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Left,
    Right,
    Case,
    Single,
}

impl Part {
    fn of_wire(byte: u8) -> Option<Part> {
        match byte {
            allowed::LEFT => Some(Part::Left),
            allowed::RIGHT => Some(Part::Right),
            CASE => Some(Part::Case),
            SINGLE_BATTERY => Some(Part::Single),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Charge {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Preset {
    Rock,
    Electronic,
    Pop,
    EnhanceVocals,
    Classical,
    Custom,
    Dirac,
}

impl Preset {
    pub(super) const ALL: [Preset; 7] = [
        Preset::Rock,
        Preset::Electronic,
        Preset::Pop,
        Preset::EnhanceVocals,
        Preset::Classical,
        Preset::Custom,
        Preset::Dirac,
    ];

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            Preset::Rock => 1,
            Preset::Electronic => 2,
            Preset::Pop => 3,
            Preset::EnhanceVocals => 4,
            Preset::Classical => 5,
            Preset::Custom => 6,
            Preset::Dirac => 7,
        }
    }

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            Preset::Rock => "rock",
            Preset::Electronic => "electronic",
            Preset::Pop => "pop",
            Preset::EnhanceVocals => "vocals",
            Preset::Classical => "classical",
            Preset::Custom => "custom",
            Preset::Dirac => "dirac",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Preset::Rock => "Rock",
            Preset::Electronic => "Electronic",
            Preset::Pop => "Pop",
            Preset::EnhanceVocals => "Enhance vocals",
            Preset::Classical => "Classical",
            Preset::Custom => "Custom",
            Preset::Dirac => "Dirac Opteo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeldPreset {
    Known(Preset),
    Other,
}

impl HeldPreset {
    fn of_wire(byte: u8) -> HeldPreset {
        if byte == DIRAC_AS_EAR_WEB_SENDS_IT {
            return HeldPreset::Known(Preset::Dirac);
        }
        let known = Preset::ALL.into_iter().find(|preset| preset.wire() == byte);
        known.map_or(HeldPreset::Other, HeldPreset::Known)
    }

    #[must_use]
    pub(super) fn key_and_name(self) -> (&'static str, &'static str) {
        match self {
            HeldPreset::Known(preset) => (preset.key(), preset.name()),
            HeldPreset::Other => OTHER_PRESET,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BassStep(u8);

impl BassStep {
    pub(super) const LAST: u8 = allowed::BASS_STEPS - 1;

    #[must_use]
    pub(super) fn of_index(index: u64) -> Option<BassStep> {
        let index = u8::try_from(index).ok()?;
        (index <= BassStep::LAST).then_some(BassStep(index))
    }

    #[must_use]
    pub(super) fn of_wire(level: u8) -> Option<BassStep> {
        let whole_steps = level.is_multiple_of(allowed::BASS_WIRE_PER_STEP);
        let index = (level / allowed::BASS_WIRE_PER_STEP).checked_sub(1)?;
        (whole_steps && index <= BassStep::LAST).then_some(BassStep(index))
    }

    #[must_use]
    pub(super) fn index(self) -> u8 {
        self.0
    }

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        (self.0 + 1) * allowed::BASS_WIRE_PER_STEP
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Query {
    DeviceInfo,
    Battery,
    Ring,
    Noise,
    LowLatency,
    InEar,
    Preset,
    Bass,
    Firmware,
}

impl Query {
    fn command(self) -> u16 {
        match self {
            Query::DeviceInfo => allowed::ASK_DEVICE_INFO,
            Query::Battery => allowed::ASK_BATTERY,
            Query::Ring => allowed::ASK_RING,
            Query::Noise => allowed::ASK_NOISE,
            Query::LowLatency => allowed::ASK_LOW_LATENCY,
            Query::InEar => allowed::ASK_IN_EAR,
            Query::Preset => allowed::ASK_PRESET,
            Query::Bass => allowed::ASK_BASS,
            Query::Firmware => allowed::ASK_FIRMWARE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    Noise(NoiseMode),
    LowLatency(bool),
    InEar(bool),
    Preset(Preset),
    Bass { on: bool, step: BassStep },
}

impl Setting {
    #[must_use]
    pub(super) fn read_back_with(self) -> Query {
        match self {
            Setting::Noise(_) => Query::Noise,
            Setting::LowLatency(_) => Query::LowLatency,
            Setting::InEar(_) => Query::InEar,
            Setting::Preset(_) => Query::Preset,
            Setting::Bass { .. } => Query::Bass,
        }
    }

    fn command_and_payload(self) -> (u16, Vec<u8>) {
        match self {
            Setting::Noise(mode) => (
                allowed::SET_NOISE,
                vec![allowed::NOISE_MODE_KIND, mode.wire(), 0],
            ),
            Setting::LowLatency(on) => {
                let value = if on {
                    allowed::LATENCY_ON
                } else {
                    allowed::LATENCY_OFF
                };
                (allowed::SET_LOW_LATENCY, vec![value])
            }
            Setting::InEar(on) => {
                let [first, second] = allowed::IN_EAR_LEAD;
                (allowed::SET_IN_EAR, vec![first, second, u8::from(on)])
            }
            Setting::Preset(preset) => (allowed::SET_PRESET, vec![preset.wire(), 0]),
            Setting::Bass { on, step } => (allowed::SET_BASS, vec![u8::from(on), step.wire()]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Ask(Query),
    Set(Setting),
    Ring { side: Option<Side>, on: bool },
}

impl Request {
    fn command_and_payload(self) -> (u16, Vec<u8>) {
        match self {
            Request::Ask(query) => (query.command(), Vec::new()),
            Request::Set(setting) => setting.command_and_payload(),
            Request::Ring { side: None, on } => (allowed::SET_RING, vec![u8::from(on)]),
            Request::Ring {
                side: Some(side),
                on,
            } => (allowed::SET_RING, vec![side.wire(), u8::from(on)]),
        }
    }

    #[must_use]
    pub(super) fn command(self) -> u16 {
        self.command_and_payload().0
    }

    pub(super) fn frame(self, fsn: u8) -> Result<Vec<u8>, NeverSent> {
        let (command, payload) = self.command_and_payload();
        allowed::sendable(command, &payload)?;
        Ok(frame::encoded(command, fsn, &payload))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Numbered {
    pub fsn: u8,
    pub request: Request,
}

#[must_use]
pub(super) fn acknowledges(frame: &Frame, command: u16, fsn: u8) -> bool {
    let from_the_accessory = frame.command & REQUEST_BIT == 0;
    let same_command = frame.command | REQUEST_BIT == command | REQUEST_BIT;
    from_the_accessory && same_command && frame.fsn == fsn
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    DeviceInfo,
    Battery(Vec<(Part, Charge)>),
    Ring(Vec<(Part, bool)>),
    Noise {
        mode: NoiseMode,
        strength: Option<Strength>,
    },
    LowLatency(bool),
    InEar(bool),
    Preset(HeldPreset),
    Bass {
        on: bool,
        level: u8,
    },
    Firmware(String),
}

impl Heard {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame) -> Option<Heard> {
        if !frame.is_ok() {
            return None;
        }
        let payload = frame.payload.as_slice();
        match frame.command | REQUEST_BIT {
            allowed::ASK_DEVICE_INFO => Some(Heard::DeviceInfo),
            allowed::ASK_BATTERY | PUSHED_BATTERY => parse::battery(payload).map(Heard::Battery),
            allowed::ASK_RING => parse::ring(payload).map(Heard::Ring),
            allowed::ASK_NOISE | PUSHED_NOISE => parse::noise(payload),
            allowed::ASK_LOW_LATENCY => match payload {
                [allowed::LATENCY_ON] => Some(Heard::LowLatency(true)),
                [allowed::LATENCY_OFF | LATENCY_NEVER_SET] => Some(Heard::LowLatency(false)),
                _ => None,
            },
            allowed::ASK_IN_EAR => match payload {
                [_, _, on @ (0 | 1), ..] => Some(Heard::InEar(*on == 1)),
                _ => None,
            },
            allowed::ASK_PRESET => {
                let preset = payload.first().copied().map(HeldPreset::of_wire);
                preset.map(Heard::Preset)
            }
            allowed::ASK_BASS => match payload {
                [on @ (0 | 1), level, ..] => Some(Heard::Bass {
                    on: *on == 1,
                    level: *level,
                }),
                _ => None,
            },
            allowed::ASK_FIRMWARE => parse::firmware(payload).map(Heard::Firmware),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
