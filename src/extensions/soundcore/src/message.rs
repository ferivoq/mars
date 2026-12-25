use super::battery;
use super::battery::Cells;
use super::battery::Tws;
use super::command;
use super::equalizer::Preset;
use super::forbidden;
use super::forbidden::NeverSent;
use super::frame;
use super::frame::Frame;
use super::model::Features;
use super::modes::SoundModes;
use super::state_layout::Reported;
use super::switch::Flag;

const CASE_AT: usize = 2;
const PAIR_LEVEL_BYTES_AT_MOST: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    State(Option<Box<Reported>>),
    Tws(Tws),
    Level(u8),
    PairLevels {
        left: u8,
        right: u8,
        case: Option<u8>,
    },
    Charging(bool),
    PairCharging {
        left: bool,
        right: bool,
    },
    SoundModes(SoundModes),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    AskState,
    SetSoundModes(SoundModes),
    SetEqualizer(Preset),
    SetFlag(Flag, bool),
}

impl Heard {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame, features: &Features) -> Option<Heard> {
        let body = frame.body.as_slice();
        match frame.command {
            command::STATE => {
                let reported = features.state.and_then(|layout| layout.read(body));
                Some(Heard::State(reported.map(Box::new)))
            }
            command::TWS_STATUS => match features.cells {
                Cells::Pair { .. } => Tws::read(body).map(Heard::Tws),
                Cells::Single => None,
            },
            command::BATTERY_LEVEL => levels(features.cells, body),
            command::BATTERY_CHARGING => charging(features.cells, body),
            command::SOUND_MODES_CHANGED => {
                let modes = SoundModes::read(features.modes?, body);
                modes.map(Heard::SoundModes)
            }
            _ => None,
        }
    }
}

fn levels(cells: Cells, body: &[u8]) -> Option<Heard> {
    match (cells, body) {
        (Cells::Single, &[level]) => Some(Heard::Level(level)),
        (Cells::Pair { case }, &[left, right, ..]) if body.len() <= PAIR_LEVEL_BYTES_AT_MOST => {
            let case = body.get(CASE_AT).copied().filter(|_| case);
            Some(Heard::PairLevels { left, right, case })
        }
        (Cells::Single | Cells::Pair { .. }, _) => None,
    }
}

fn charging(cells: Cells, body: &[u8]) -> Option<Heard> {
    match (cells, body) {
        (Cells::Single, &[single]) => Some(Heard::Charging(battery::is_charging(single))),
        (Cells::Pair { .. }, &[left, right]) => Some(Heard::PairCharging {
            left: battery::is_charging(left),
            right: battery::is_charging(right),
        }),
        (Cells::Single | Cells::Pair { .. }, _) => None,
    }
}

impl Request {
    pub(super) fn frame(self) -> Result<Vec<u8>, NeverSent> {
        let (id, body) = match self {
            Request::AskState => (command::STATE, Vec::new()),
            Request::SetSoundModes(modes) => (command::SET_SOUND_MODES, modes.body().to_vec()),
            Request::SetEqualizer(preset) => (command::SET_EQUALIZER, preset.body()),
            Request::SetFlag(flag, on) => (flag.command(), vec![u8::from(on)]),
        };
        forbidden::sendable(id, &body)?;
        Ok(frame::to_device(id, &body))
    }
}

#[cfg(test)]
mod tests;
