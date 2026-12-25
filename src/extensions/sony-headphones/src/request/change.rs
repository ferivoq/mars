use super::Change;
use super::EqValues;
use super::Generation;
use super::Query;
use crate::frame::Table;
use crate::ids;
use crate::noise::Noise;
use crate::readings::Slot;

const ON_WHEN_ZERO: [u8; 2] = [0x01, 0x00];
const EFFECT_OFF: u8 = 0x00;
const NC_VALUE_WHEN_OFF: u8 = 0x00;
const EFFECT_ADJUSTED: u8 = 0x11;
const AMBIENT_LEVEL_ADJUSTMENT: u8 = 0x01;
const CHANGED: u8 = 0x01;
const NO_PREVIEW: u8 = 0x01;
const FEEDBACK_SOUND_ON: u8 = 0x00;
const PRESET_WITH_NO_VALUES: u8 = 0x00;
const TIMED_AT_MOST: u8 = 0x0f;
const NO_LAST_TIME: u8 = 0x00;

fn zero_when(on: bool) -> u8 {
    ON_WHEN_ZERO[usize::from(on)]
}

fn noise_payload(noise: Noise) -> Vec<u8> {
    let set = ids::NOISE_PARAM + ids::SET;
    match noise {
        Noise::V1 {
            on,
            kind,
            value,
            voice,
            level,
        } => {
            let (effect, value) = if on {
                (EFFECT_ADJUSTED, value)
            } else {
                (EFFECT_OFF, NC_VALUE_WHEN_OFF)
            };
            let ambient = [AMBIENT_LEVEL_ADJUSTMENT, u8::from(voice), level];
            let mut payload = vec![set, ids::NOISE_AND_AMBIENT_V1, effect, kind.wire(), value];
            payload.extend_from_slice(&ambient);
            payload
        }
        Noise::V2 {
            on,
            ambient,
            voice,
            level,
        } => {
            let state = [u8::from(on), u8::from(ambient), u8::from(voice), level];
            let mut payload = vec![set, ids::NOISE_AND_AMBIENT_V2, CHANGED];
            payload.extend_from_slice(&state);
            payload
        }
    }
}

fn eq_preset_payload(generation: Generation, preset: u8) -> Vec<u8> {
    let inquired = match generation {
        Generation::V1 => ids::EQ_PRESET_V1,
        Generation::V2 => ids::EQ_PRESET_V2,
    };
    vec![
        ids::EQ_PARAM + ids::SET,
        inquired,
        preset,
        PRESET_WITH_NO_VALUES,
    ]
}

fn eq_values_payload(values: EqValues) -> Vec<u8> {
    let steps = values.steps();
    let count = u8::try_from(steps.len()).expect("the equalizer's values are ten at most");
    let mut payload = vec![
        ids::EQ_PARAM + ids::SET,
        ids::EQ_PRESET_V2,
        ids::EQ_MANUAL,
        count,
    ];
    payload.extend_from_slice(steps);
    payload
}

fn upscaling_payload(generation: Generation, on: bool) -> Vec<u8> {
    let set = ids::AUDIO_PARAM + ids::SET;
    match generation {
        Generation::V1 => vec![set, ids::UPSCALING_V1, ids::FIXED_VALUE, u8::from(on)],
        Generation::V2 => vec![set, ids::UPSCALING_V2, u8::from(on)],
    }
}

fn auto_power_off_payload(generation: Generation, code: u8) -> Vec<u8> {
    let last = if code <= TIMED_AT_MOST {
        code
    } else {
        NO_LAST_TIME
    };
    match generation {
        Generation::V1 => {
            let set = ids::SYSTEM_PARAM + ids::SET;
            vec![
                set,
                ids::SYSTEM_AUTO_OFF_V1,
                ids::AUTO_OFF_ELEMENTS_V1,
                code,
                last,
            ]
        }
        Generation::V2 => {
            vec![
                ids::POWER_PARAM + ids::SET,
                ids::POWER_AUTO_OFF_WEARING,
                code,
                last,
            ]
        }
    }
}

fn switch_payload(generation: Generation, slot: Slot, on: bool) -> Vec<u8> {
    let set = ids::GENERAL_PARAM + ids::SET;
    match generation {
        Generation::V1 => vec![set, slot.wire(), ids::GENERAL_BOOLEAN_V1, u8::from(on)],
        Generation::V2 => vec![set, slot.wire(), ids::GENERAL_BOOLEAN_V2, zero_when(on)],
    }
}

fn voice_guidance_payload(generation: Generation, on: bool) -> Vec<u8> {
    let set = ids::VOICE_GUIDANCE_PARAM + ids::SET;
    let setting = ids::VOICE_GUIDANCE_SETTING;
    match generation {
        Generation::V1 => vec![set, setting, ids::VOICE_GUIDANCE_ON_OFF_V1, u8::from(on)],
        Generation::V2 => vec![set, setting, zero_when(on)],
    }
}

impl Change {
    #[must_use]
    pub(crate) fn payload(self) -> (Table, Vec<u8>) {
        let system = ids::SYSTEM_PARAM + ids::SET;
        let speak_to_chat = ids::SYSTEM_SPEAK_TO_CHAT;
        let payload = match self {
            Change::Noise(noise) => noise_payload(noise),
            Change::EqPreset(generation, preset) => eq_preset_payload(generation, preset),
            Change::EqValues(values) => eq_values_payload(values),
            Change::Upscaling(generation, on) => upscaling_payload(generation, on),
            Change::AutoPowerOff(generation, code) => auto_power_off_payload(generation, code),
            Change::Switch {
                generation,
                slot,
                on,
            } => switch_payload(generation, slot, on),
            Change::VoiceGuidance(generation, on) => voice_guidance_payload(generation, on),
            Change::VoiceGuidanceVolume(volume) => vec![
                ids::VOICE_GUIDANCE_PARAM + ids::SET,
                ids::VOICE_GUIDANCE_VOLUME,
                volume.to_be_bytes()[0],
                FEEDBACK_SOUND_ON,
            ],
            Change::SpeakToChat(on) => vec![system, speak_to_chat, zero_when(on), NO_PREVIEW],
            Change::SpeakToChatTuning {
                sensitivity,
                timeout,
            } => vec![
                ids::SYSTEM_EXT_PARAM + ids::SET,
                speak_to_chat,
                sensitivity,
                timeout,
            ],
            Change::PauseWhenTakenOff(on) => {
                vec![system, ids::SYSTEM_PAUSE_ON_REMOVAL, zero_when(on)]
            }
        };
        (self.table(), payload)
    }

    fn table(self) -> Table {
        match self {
            Change::VoiceGuidance(..) | Change::VoiceGuidanceVolume(_) => Table::Two,
            Change::Noise(_)
            | Change::EqPreset(..)
            | Change::EqValues(_)
            | Change::Upscaling(..)
            | Change::AutoPowerOff(..)
            | Change::Switch { .. }
            | Change::SpeakToChat(_)
            | Change::SpeakToChatTuning { .. }
            | Change::PauseWhenTakenOff(_) => Table::One,
        }
    }

    #[must_use]
    pub(crate) fn read_back(self) -> Query {
        match self {
            Change::Noise(Noise::V1 { .. }) => Query::Noise(Generation::V1),
            Change::Noise(Noise::V2 { .. }) => Query::Noise(Generation::V2),
            Change::EqPreset(generation, _) => Query::Eq(generation),
            Change::EqValues(_) => Query::Eq(Generation::V2),
            Change::Upscaling(generation, _) => Query::Upscaling(generation),
            Change::AutoPowerOff(generation, _) => Query::AutoPowerOff(generation),
            Change::Switch { slot, .. } => Query::Switch(slot),
            Change::VoiceGuidance(generation, _) => Query::VoiceGuidance(generation),
            Change::VoiceGuidanceVolume(_) => Query::VoiceGuidanceVolume,
            Change::SpeakToChat(_) => Query::SpeakToChat,
            Change::SpeakToChatTuning { .. } => Query::SpeakToChatTuning,
            Change::PauseWhenTakenOff(_) => Query::PauseWhenTakenOff,
        }
    }
}
