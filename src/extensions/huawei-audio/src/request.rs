use std::time::Duration;

use super::forbidden;
use super::forbidden::NeverSent;
use super::frame;
use super::frame::Id;
use super::gesture::Gesture;
use super::gesture::Side;
use super::ids;
use super::switch::Switch;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const VALUE: u8 = 1;
const LOW_LATENCY_HELD: u8 = 2;
const BATTERY_TAGS: [u8; 3] = [1, 2, 3];
const ABOUT_TAGS_UP_TO: u8 = 0x18;
const EQUALIZER_TAGS_UP_TO: u8 = 8;
const KEEP_THE_LEVEL: u8 = 0xff;
const NO_LEVEL: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoiseMode {
    Off,
    Anc,
    Awareness,
}

impl NoiseMode {
    pub(super) const ALL: [NoiseMode; 3] = [NoiseMode::Off, NoiseMode::Anc, NoiseMode::Awareness];

    #[must_use]
    pub(super) fn code(self) -> u8 {
        match self {
            NoiseMode::Off => 0,
            NoiseMode::Anc => 1,
            NoiseMode::Awareness => 2,
        }
    }

    #[must_use]
    pub(super) fn of_code(code: u8) -> Option<NoiseMode> {
        NoiseMode::ALL.into_iter().find(|mode| mode.code() == code)
    }

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            NoiseMode::Off => "off",
            NoiseMode::Anc => "anc",
            NoiseMode::Awareness => "awareness",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            NoiseMode::Off => "Off",
            NoiseMode::Anc => "Noise canceling",
            NoiseMode::Awareness => "Awareness",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Read {
    Battery,
    About,
    Noise,
    AutoPause,
    LowLatency,
    SoundQuality,
    Equalizer,
    Gesture(Gesture),
}

impl Read {
    #[must_use]
    pub(super) fn id(self) -> Id {
        match self {
            Read::Battery => ids::BATTERY_READ,
            Read::About => ids::ABOUT_READ,
            Read::Noise => ids::NOISE_READ,
            Read::AutoPause => ids::AUTO_PAUSE_READ,
            Read::LowLatency => ids::LOW_LATENCY,
            Read::SoundQuality => ids::SOUND_QUALITY_READ,
            Read::Equalizer => ids::EQUALIZER_READ,
            Read::Gesture(gesture) => gesture.read_id(),
        }
    }

    fn tags(self) -> Vec<u8> {
        match self {
            Read::Battery => BATTERY_TAGS.to_vec(),
            Read::About => (0..=ABOUT_TAGS_UP_TO).collect(),
            Read::Noise | Read::Gesture(_) => vec![LEFT, RIGHT],
            Read::AutoPause | Read::SoundQuality => vec![VALUE],
            Read::LowLatency => vec![LOW_LATENCY_HELD],
            Read::Equalizer => (1..=EQUALIZER_TAGS_UP_TO).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    Noise {
        mode: NoiseMode,
        level: Option<u8>,
    },
    Equalizer(u8),
    Gesture {
        gesture: Gesture,
        side: Side,
        code: u8,
    },
    Switch(Switch, bool),
}

impl Setting {
    #[must_use]
    pub(super) fn write_id(self) -> Id {
        match self {
            Setting::Noise { .. } => ids::NOISE_WRITE,
            Setting::Equalizer(_) => ids::EQUALIZER_WRITE,
            Setting::Gesture { gesture, .. } => gesture.write_id(),
            Setting::Switch(switch, _) => switch.write_id(),
        }
    }

    #[must_use]
    pub(super) fn read_back(self) -> Read {
        match self {
            Setting::Noise { .. } => Read::Noise,
            Setting::Equalizer(_) => Read::Equalizer,
            Setting::Gesture { gesture, .. } => Read::Gesture(gesture),
            Setting::Switch(switch, _) => switch.read(),
        }
    }

    #[must_use]
    pub(super) fn settles_in(self) -> Duration {
        match self {
            Setting::Switch(switch, _) => switch.settles_in(),
            Setting::Noise { .. } | Setting::Equalizer(_) | Setting::Gesture { .. } => {
                Duration::ZERO
            }
        }
    }

    fn tlvs(self) -> Vec<(u8, Vec<u8>)> {
        match self {
            Setting::Noise {
                mode: NoiseMode::Off,
                ..
            } => {
                vec![(VALUE, vec![NoiseMode::Off.code(), NO_LEVEL])]
            }
            Setting::Noise { mode, level } => {
                vec![(VALUE, vec![mode.code(), level.unwrap_or(KEEP_THE_LEVEL)])]
            }
            Setting::Equalizer(preset) => vec![(VALUE, vec![preset])],
            Setting::Gesture { side, code, .. } => match side {
                Side::Left => vec![(LEFT, vec![code])],
                Side::Right => vec![(RIGHT, vec![code])],
                Side::Both => vec![(LEFT, vec![code]), (RIGHT, vec![code])],
            },
            Setting::Switch(_, on) => vec![(VALUE, vec![u8::from(on)])],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Read(Read),
    Set(Setting),
}

impl Request {
    pub(super) fn frame(self) -> Result<Vec<u8>, NeverSent> {
        let (id, tlvs) = match self {
            Request::Read(read) => {
                let empty = read.tags().into_iter().map(|tag| (tag, Vec::new()));
                (read.id(), empty.collect())
            }
            Request::Set(setting) => (setting.write_id(), setting.tlvs()),
        };
        let values = tlvs.iter().map(|(tag, value)| (*tag, value.len()));
        forbidden::sendable(id, &values.collect::<Vec<_>>())?;
        let tlvs: Vec<(u8, &[u8])> = tlvs
            .iter()
            .map(|(tag, value)| (*tag, value.as_slice()))
            .collect();
        frame::encoded(id, &tlvs).map_err(|_| NeverSent::NotOneFrame)
    }
}

#[cfg(test)]
mod tests;
