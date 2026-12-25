use super::forbidden;
use super::forbidden::NeverSent;
use super::frame;
use super::frame::Kind;
use super::frame::Table;
use super::ids;
use super::noise::Noise;
use super::readings::Cells;
use super::readings::Slot;

pub(super) const EQ_VALUES_AT_MOST: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Generation {
    V1,
    V2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gauge {
    V1(Cells),
    V2 { cells: Cells, with_threshold: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Query {
    ProtocolInfo,
    ModelName,
    Firmware,
    Functions(Table),
    Battery(Gauge),
    Codec(Generation),
    Noise(Generation),
    EqOffer(Generation),
    Eq(Generation),
    Upscaling(Generation),
    AutoPowerOffOffer,
    AutoPowerOff(Generation),
    SwitchName(Slot),
    Switch(Slot),
    VoiceGuidance(Generation),
    VoiceGuidanceVolume,
    SpeakToChat,
    SpeakToChatTuning,
    PauseWhenTakenOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EqValues {
    pub count: usize,
    pub steps: [u8; EQ_VALUES_AT_MOST],
}

impl EqValues {
    #[must_use]
    pub(super) fn of(steps: &[u8]) -> Option<EqValues> {
        let mut held = [0; EQ_VALUES_AT_MOST];
        held.get_mut(..steps.len())?.copy_from_slice(steps);
        Some(EqValues {
            count: steps.len(),
            steps: held,
        })
    }

    #[must_use]
    pub(super) fn steps(&self) -> &[u8] {
        &self.steps[..self.count]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Noise(Noise),
    EqPreset(Generation, u8),
    EqValues(EqValues),
    Upscaling(Generation, bool),
    AutoPowerOff(Generation, u8),
    Switch {
        generation: Generation,
        slot: Slot,
        on: bool,
    },
    VoiceGuidance(Generation, bool),
    VoiceGuidanceVolume(i8),
    SpeakToChat(bool),
    SpeakToChatTuning {
        sensitivity: u8,
        timeout: u8,
    },
    PauseWhenTakenOff(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Ask(Query),
    Set(Change),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Acknowledge {
        seq: u8,
    },
    Command {
        seq: u8,
        generation: Generation,
        command: Command,
    },
}

impl Request {
    pub(super) fn frame(self) -> Result<Vec<u8>, NeverSent> {
        match self {
            Request::Acknowledge { seq } => Ok(frame::encoded(Kind::Ack, seq, &[])),
            Request::Command {
                seq,
                generation,
                command,
            } => {
                let (table, payload) = command.payload();
                forbidden::sendable(generation, table, &payload)?;
                Ok(frame::encoded(Kind::Data(table), seq, &payload))
            }
        }
    }
}

impl Command {
    #[must_use]
    pub(super) fn payload(self) -> (Table, Vec<u8>) {
        match self {
            Command::Ask(query) => query.payload(),
            Command::Set(change) => change.payload(),
        }
    }
}

impl Gauge {
    fn payload(self) -> Vec<u8> {
        match self {
            Gauge::V1(cells) => vec![ids::BATTERY_V1, cells.wire()],
            Gauge::V2 {
                cells,
                with_threshold: false,
            } => vec![ids::BATTERY_V2, cells.wire()],
            Gauge::V2 {
                cells,
                with_threshold: true,
            } => vec![ids::BATTERY_V2, cells.wire() | ids::BATTERY_WITH_THRESHOLD],
        }
    }
}

impl Query {
    #[must_use]
    pub(super) fn payload(self) -> (Table, Vec<u8>) {
        use Generation::V1;
        use Generation::V2;
        let one = |payload: Vec<u8>| (Table::One, payload);
        let two = |payload: Vec<u8>| (Table::Two, payload);
        match self {
            Query::ProtocolInfo => one(vec![ids::PROTOCOL_INFO, ids::FIXED_VALUE]),
            Query::ModelName => one(vec![ids::DEVICE_INFO, ids::MODEL_NAME]),
            Query::Firmware => one(vec![ids::DEVICE_INFO, ids::FIRMWARE]),
            Query::Functions(table) => (table, vec![ids::SUPPORT_FUNCTION, ids::FIXED_VALUE]),
            Query::Battery(gauge) => one(gauge.payload()),
            Query::Codec(V1) => one(vec![ids::CODEC_V1, ids::FIXED_VALUE]),
            Query::Codec(V2) => one(vec![ids::CODEC_V2, ids::CODEC_V2_AUDIO]),
            Query::Noise(V1) => one(vec![ids::NOISE_PARAM, ids::NOISE_AND_AMBIENT_V1]),
            Query::Noise(V2) => one(vec![ids::NOISE_PARAM, ids::NOISE_AND_AMBIENT_V2]),
            Query::EqOffer(V1) => one(vec![ids::EQ_CAPABILITY, ids::EQ_PRESET_V1, ids::ENGLISH]),
            Query::EqOffer(V2) => one(vec![ids::EQ_CAPABILITY, ids::EQ_PRESET_V2, ids::ENGLISH]),
            Query::Eq(V1) => one(vec![ids::EQ_PARAM, ids::EQ_PRESET_V1]),
            Query::Eq(V2) => one(vec![ids::EQ_PARAM, ids::EQ_PRESET_V2]),
            Query::Upscaling(V1) => one(vec![ids::AUDIO_PARAM, ids::UPSCALING_V1]),
            Query::Upscaling(V2) => one(vec![ids::AUDIO_PARAM, ids::UPSCALING_V2]),
            Query::AutoPowerOffOffer => one(vec![ids::SYSTEM_CAPABILITY, ids::SYSTEM_AUTO_OFF_V1]),
            Query::AutoPowerOff(V1) => one(vec![ids::SYSTEM_PARAM, ids::SYSTEM_AUTO_OFF_V1]),
            Query::AutoPowerOff(V2) => one(vec![ids::POWER_PARAM, ids::POWER_AUTO_OFF_WEARING]),
            Query::SwitchName(slot) => {
                one(vec![ids::GENERAL_CAPABILITY, slot.wire(), ids::ENGLISH])
            }
            Query::Switch(slot) => one(vec![ids::GENERAL_PARAM, slot.wire()]),
            Query::VoiceGuidance(V1) => two(vec![
                ids::VOICE_GUIDANCE_PARAM,
                ids::VOICE_GUIDANCE_SETTING,
                ids::VOICE_GUIDANCE_ON_OFF_V1,
            ]),
            Query::VoiceGuidance(V2) => {
                two(vec![ids::VOICE_GUIDANCE_PARAM, ids::VOICE_GUIDANCE_SETTING])
            }
            Query::VoiceGuidanceVolume => {
                two(vec![ids::VOICE_GUIDANCE_PARAM, ids::VOICE_GUIDANCE_VOLUME])
            }
            Query::SpeakToChat => one(vec![ids::SYSTEM_PARAM, ids::SYSTEM_SPEAK_TO_CHAT]),
            Query::SpeakToChatTuning => one(vec![ids::SYSTEM_EXT_PARAM, ids::SYSTEM_SPEAK_TO_CHAT]),
            Query::PauseWhenTakenOff => one(vec![ids::SYSTEM_PARAM, ids::SYSTEM_PAUSE_ON_REMOVAL]),
        }
    }
}

mod change;

#[cfg(test)]
mod tests;
