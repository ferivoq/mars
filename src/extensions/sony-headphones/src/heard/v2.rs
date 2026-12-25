use super::AMBIENT_LEVEL_AT_MOST;
use super::Heard;
use super::after_prefixed;
use super::eq;
use super::eq_offer;
use super::flag;
use super::zero_is_on;
use crate::ids;
use crate::noise::Noise;
use crate::readings::Cells;
use crate::readings::Named;
use crate::readings::Slot;
use crate::readings::cell_present;

const NOTIFIED: [u8; 9] = [
    ids::CODEC_V2,
    ids::BATTERY_V2,
    ids::POWER_PARAM,
    ids::EQ_PARAM,
    ids::NOISE_PARAM,
    ids::GENERAL_PARAM,
    ids::AUDIO_PARAM,
    ids::SYSTEM_PARAM,
    ids::SYSTEM_EXT_PARAM,
];
const ONLY_RETURNED: [u8; 2] = [ids::EQ_CAPABILITY, ids::GENERAL_CAPABILITY];
const CHARGING: u8 = 0x01;

fn asked_by(id: u8) -> Option<u8> {
    let mut notified = NOTIFIED.into_iter();
    let mut only_returned = ONLY_RETURNED.into_iter();
    notified
        .find(|get| ids::answers(id, *get))
        .or_else(|| only_returned.find(|get| id == get + ids::RET))
}

pub(super) fn table_one(id: u8, rest: &[u8]) -> Option<Heard> {
    match (asked_by(id)?, rest) {
        (ids::BATTERY_V2, _) => battery(rest),
        (ids::CODEC_V2, [ids::CODEC_V2_AUDIO, codec]) => Some(Heard::Codec(*codec)),
        (ids::POWER_PARAM, [ids::POWER_AUTO_OFF_WEARING, code, _]) => {
            Some(Heard::AutoPowerOff(*code))
        }
        (ids::EQ_CAPABILITY, [ids::EQ_PRESET_V2, offer @ ..]) => eq_offer(offer),
        (ids::EQ_PARAM, [ids::EQ_PRESET_V2, held @ ..]) => eq(held),
        (ids::NOISE_PARAM, [ids::NOISE_AND_AMBIENT_V2, state @ ..]) => Some(noise(state)),
        (ids::GENERAL_CAPABILITY, [slot, named @ ..]) => switch_name(*slot, named),
        (ids::GENERAL_PARAM, [slot, ids::GENERAL_BOOLEAN_V2, on]) => {
            Some(Heard::Switch(Slot::from_wire(*slot)?, zero_is_on(*on)?))
        }
        (ids::AUDIO_PARAM, [ids::UPSCALING_V2, on]) => flag(*on).map(Heard::Upscaling),
        (ids::SYSTEM_PARAM, [ids::SYSTEM_SPEAK_TO_CHAT, on, _]) => {
            zero_is_on(*on).map(Heard::SpeakToChat)
        }
        (ids::SYSTEM_PARAM, [ids::SYSTEM_PAUSE_ON_REMOVAL, on]) => {
            zero_is_on(*on).map(Heard::PauseWhenTakenOff)
        }
        (ids::SYSTEM_EXT_PARAM, [ids::SYSTEM_SPEAK_TO_CHAT, sensitivity, timeout]) => {
            Some(Heard::SpeakToChatTuning {
                sensitivity: *sensitivity,
                timeout: *timeout,
            })
        }
        _ => None,
    }
}

pub(super) fn table_two(id: u8, rest: &[u8]) -> Option<Heard> {
    if !ids::answers(id, ids::VOICE_GUIDANCE_PARAM) {
        return None;
    }
    match rest {
        [ids::VOICE_GUIDANCE_SETTING, on, ..] => zero_is_on(*on).map(Heard::VoiceGuidance),
        [ids::VOICE_GUIDANCE_VOLUME, volume, ..] => {
            Some(Heard::VoiceGuidanceVolume(i8::from_be_bytes([*volume])))
        }
        _ => None,
    }
}

fn battery(rest: &[u8]) -> Option<Heard> {
    let (&kind, levels) = rest.split_first()?;
    let cell = |level: u8, charging: u8| cell_present(level, charging == CHARGING);
    match (
        Cells::from_wire(kind & !ids::BATTERY_WITH_THRESHOLD)?,
        levels,
    ) {
        (Cells::Single, [level, charging, ..]) => {
            Some(Heard::BatterySingle(cell(*level, *charging)))
        }
        (Cells::Case, [level, charging, ..]) => Some(Heard::BatteryCase(cell(*level, *charging))),
        (Cells::Pair, [left, left_charging, right, right_charging, ..]) => {
            Some(Heard::BatteryPair {
                left: cell(*left, *left_charging),
                right: cell(*right, *right_charging),
            })
        }
        _ => None,
    }
}

fn noise(state: &[u8]) -> Heard {
    let held = || {
        let [_changing, on, ambient, focus, level] = state else {
            return None;
        };
        let noise = Noise::V2 {
            on: flag(*on)?,
            ambient: flag(*ambient)?,
            voice: flag(*focus)?,
            level: *level,
        };
        (*level <= AMBIENT_LEVEL_AT_MOST).then_some(noise)
    };
    Heard::Noise(held())
}

fn switch_name(slot: u8, named: &[u8]) -> Option<Heard> {
    let slot = Slot::from_wire(slot)?;
    let [kind, _format, subject @ ..] = named else {
        return None;
    };
    let (name, _summary) = after_prefixed(subject)?;
    let boolean = *kind == ids::GENERAL_BOOLEAN_V2;
    let known = Named::from_name(name).filter(|_| boolean);
    Some(Heard::SwitchName(slot, known))
}
