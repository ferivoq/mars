use super::AMBIENT_LEVEL_AT_MOST;
use super::Heard;
use super::after_prefixed;
use super::eq;
use super::eq_offer;
use super::flag;
use crate::ids;
use crate::noise::NcKind;
use crate::noise::Noise;
use crate::readings::Cells;
use crate::readings::Named;
use crate::readings::Slot;
use crate::readings::cell_present;

const NOTIFIED: [u8; 7] = [
    ids::BATTERY_V1,
    ids::CODEC_V1,
    ids::EQ_PARAM,
    ids::NOISE_PARAM,
    ids::GENERAL_PARAM,
    ids::AUDIO_PARAM,
    ids::SYSTEM_PARAM,
];
const ONLY_RETURNED: [u8; 3] = [
    ids::EQ_CAPABILITY,
    ids::GENERAL_CAPABILITY,
    ids::SYSTEM_CAPABILITY,
];
const AMBIENT_LEVEL_ADJUSTMENT: u8 = 0x01;
const EFFECT_OFF: u8 = 0x00;

fn asked_by(id: u8) -> Option<u8> {
    let mut notified = NOTIFIED.into_iter();
    let mut only_returned = ONLY_RETURNED.into_iter();
    notified
        .find(|get| ids::answers(id, *get))
        .or_else(|| only_returned.find(|get| id == get + ids::RET))
}

pub(super) fn table_one(id: u8, rest: &[u8]) -> Option<Heard> {
    match (asked_by(id)?, rest) {
        (ids::BATTERY_V1, _) => battery(rest),
        (ids::CODEC_V1, [ids::FIXED_VALUE, codec]) => Some(Heard::Codec(*codec)),
        (ids::EQ_CAPABILITY, [ids::EQ_PRESET_V1, offer @ ..]) => eq_offer(offer),
        (ids::EQ_PARAM, [ids::EQ_PRESET_V1, held @ ..]) => eq(held),
        (ids::NOISE_PARAM, [ids::NOISE_AND_AMBIENT_V1, state @ ..]) => noise(state),
        (ids::GENERAL_CAPABILITY, [slot, named @ ..]) => switch_name(*slot, named),
        (ids::GENERAL_PARAM, [slot, ids::GENERAL_BOOLEAN_V1, on]) => {
            Some(Heard::Switch(Slot::from_wire(*slot)?, flag(*on)?))
        }
        (ids::AUDIO_PARAM, [ids::UPSCALING_V1, ids::FIXED_VALUE, on]) => {
            flag(*on).map(Heard::Upscaling)
        }
        (ids::SYSTEM_CAPABILITY, [ids::SYSTEM_AUTO_OFF_V1, count, codes @ ..]) => {
            let whole = codes.len() == usize::from(*count);
            whole.then(|| Heard::AutoPowerOffOffer(codes.to_vec()))
        }
        (ids::SYSTEM_PARAM, [ids::SYSTEM_AUTO_OFF_V1, ids::AUTO_OFF_ELEMENTS_V1, code, _]) => {
            Some(Heard::AutoPowerOff(*code))
        }
        _ => None,
    }
}

pub(super) fn table_two(id: u8, rest: &[u8]) -> Option<Heard> {
    if !ids::answers(id, ids::VOICE_GUIDANCE_PARAM) {
        return None;
    }
    match rest {
        [
            ids::VOICE_GUIDANCE_SETTING,
            ids::VOICE_GUIDANCE_ON_OFF_V1,
            on,
        ] => flag(*on).map(Heard::VoiceGuidance),
        _ => None,
    }
}

fn battery(rest: &[u8]) -> Option<Heard> {
    match rest {
        [kind, level, charging] => {
            let cell = cell_present(*level, flag(*charging)?);
            match Cells::from_wire(*kind)? {
                Cells::Single => Some(Heard::BatterySingle(cell)),
                Cells::Case => Some(Heard::BatteryCase(cell)),
                Cells::Pair => None,
            }
        }
        [kind, left, left_charging, right, right_charging] => {
            let pair = Cells::from_wire(*kind) == Some(Cells::Pair);
            pair.then_some(Heard::BatteryPair {
                left: cell_present(*left, flag(*left_charging)?),
                right: cell_present(*right, flag(*right_charging)?),
            })
        }
        _ => None,
    }
}

fn noise(state: &[u8]) -> Option<Heard> {
    let [effect, kind, value, ambient_kind, focus, level] = state else {
        return None;
    };
    let held = || {
        let adjustable = *ambient_kind == AMBIENT_LEVEL_ADJUSTMENT;
        let noise = Noise::V1 {
            on: *effect != EFFECT_OFF,
            kind: NcKind::from_wire(*kind)?,
            value: *value,
            voice: flag(*focus)?,
            level: *level,
        };
        let known = adjustable && *level <= AMBIENT_LEVEL_AT_MOST && noise.mode().is_some();
        known.then_some(noise)
    };
    Some(Heard::Noise(held()))
}

fn switch_name(slot: u8, named: &[u8]) -> Option<Heard> {
    let slot = Slot::from_wire(slot)?;
    let (_format, subject) = named.split_first()?;
    let (name, summary) = after_prefixed(subject)?;
    let (_summary, kind) = after_prefixed(summary)?;
    let boolean = kind.first() == Some(&ids::GENERAL_BOOLEAN_V1);
    let known = Named::from_name(name).filter(|_| boolean);
    Some(Heard::SwitchName(slot, known))
}
