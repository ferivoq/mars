use mars_ext_accessory::Cell;

use super::frame::Table;
use super::ids;
use super::noise::Noise;
use super::readings::Eq;
use super::readings::EqOffer;
use super::readings::Named;
use super::readings::Slot;
use super::request::EqValues;
use super::request::Generation;

mod v1;
mod v2;

pub(super) const AMBIENT_LEVEL_AT_MOST: u8 = 20;
const TEXT_BYTES_AT_MOST: usize = 32;
const PROTOCOL_V1_BYTES: usize = 3;
const PROTOCOL_V2_BYTES: usize = 7;
const TABLE_ENABLED: u8 = 0x00;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Protocol {
        table_two: bool,
    },
    OtherGeneration,
    ModelName(String),
    Firmware(String),
    Functions(Table, Vec<u8>),
    BatterySingle(Option<Cell>),
    BatteryCase(Option<Cell>),
    BatteryPair {
        left: Option<Cell>,
        right: Option<Cell>,
    },
    Codec(u8),
    Noise(Option<Noise>),
    EqOffer(EqOffer),
    Eq(Option<Eq>),
    Upscaling(bool),
    AutoPowerOffOffer(Vec<u8>),
    AutoPowerOff(u8),
    SwitchName(Slot, Option<Named>),
    Switch(Slot, bool),
    VoiceGuidance(bool),
    VoiceGuidanceVolume(i8),
    SpeakToChat(bool),
    SpeakToChatTuning {
        sensitivity: u8,
        timeout: u8,
    },
    PauseWhenTakenOff(bool),
}

impl Heard {
    #[must_use]
    pub(super) fn in_payload(
        generation: Generation,
        table: Table,
        payload: &[u8],
    ) -> Option<Heard> {
        let (&id, rest) = payload.split_first()?;
        let shared = shared(generation, table, id, rest);
        shared.or_else(|| match (generation, table) {
            (Generation::V1, Table::One) => v1::table_one(id, rest),
            (Generation::V1, Table::Two) => v1::table_two(id, rest),
            (Generation::V2, Table::One) => v2::table_one(id, rest),
            (Generation::V2, Table::Two) => v2::table_two(id, rest),
        })
    }
}

fn shared(generation: Generation, table: Table, id: u8, rest: &[u8]) -> Option<Heard> {
    if id == ids::SUPPORT_FUNCTION + ids::RET {
        return functions(generation, rest).map(|listed| Heard::Functions(table, listed));
    }
    if table != Table::One {
        return None;
    }
    if id == ids::PROTOCOL_INFO + ids::RET {
        return Some(protocol(generation, rest));
    }
    if id != ids::DEVICE_INFO + ids::RET {
        return None;
    }
    match rest {
        [ids::MODEL_NAME, text @ ..] => prefixed_text(text).map(Heard::ModelName),
        [ids::FIRMWARE, text @ ..] => prefixed_text(text).map(Heard::Firmware),
        _ => None,
    }
}

fn protocol(generation: Generation, rest: &[u8]) -> Heard {
    match (generation, rest.len()) {
        (Generation::V1, PROTOCOL_V1_BYTES) => Heard::Protocol { table_two: true },
        (Generation::V2, PROTOCOL_V2_BYTES) if rest[5] == TABLE_ENABLED => Heard::Protocol {
            table_two: rest[6] == TABLE_ENABLED,
        },
        _ => Heard::OtherGeneration,
    }
}

fn functions(generation: Generation, rest: &[u8]) -> Option<Vec<u8>> {
    let [ids::FIXED_VALUE, count, entries @ ..] = rest else {
        return None;
    };
    let bytes_each = match generation {
        Generation::V1 => 1,
        Generation::V2 => 2,
    };
    if entries.len() != usize::from(*count) * bytes_each {
        return None;
    }
    Some(entries.iter().copied().step_by(bytes_each).collect())
}

fn prefixed_text(bytes: &[u8]) -> Option<String> {
    let (&length, text) = bytes.split_first()?;
    let readable = text
        .iter()
        .all(|byte| byte.is_ascii_graphic() || *byte == b' ');
    if text.len() != usize::from(length) || text.len() > TEXT_BYTES_AT_MOST || !readable {
        return None;
    }
    String::from_utf8(text.to_vec()).ok()
}

fn after_prefixed(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&length, rest) = bytes.split_first()?;
    rest.split_at_checked(usize::from(length))
}

fn flag(byte: u8) -> Option<bool> {
    match byte {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn zero_is_on(byte: u8) -> Option<bool> {
    flag(byte).map(|off| !off)
}

fn eq_offer(rest: &[u8]) -> Option<Heard> {
    let [values, steps, count, named @ ..] = rest else {
        return None;
    };
    let mut entries = named;
    let mut presets = Vec::with_capacity(usize::from(*count));
    for _ in 0..*count {
        let (&preset, name) = entries.split_first()?;
        presets.push(preset);
        entries = after_prefixed(name)?.1;
    }
    entries.is_empty().then_some(Heard::EqOffer(EqOffer {
        values: usize::from(*values),
        steps: *steps,
        presets,
    }))
}

fn eq(rest: &[u8]) -> Option<Heard> {
    let [preset, count, steps @ ..] = rest else {
        return None;
    };
    if steps.len() != usize::from(*count) {
        return None;
    }
    let values = EqValues::of(steps);
    Some(Heard::Eq(values.map(|values| Eq {
        preset: *preset,
        values,
    })))
}

#[cfg(test)]
mod tests;
