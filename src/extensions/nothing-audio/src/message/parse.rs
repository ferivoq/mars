use super::Charge;
use super::Heard;
use super::Part;
use crate::allowed;
use crate::noise::NoiseMode;
use crate::noise::Strength;

pub(super) const FIRMWARE_CHARS_AT_MOST: usize = 32;

const CHARGING_BIT: u8 = 0x80;
const PERCENT_AT_MOST: u8 = 100;
const PAIR_BYTES: usize = 2;
const NOISE_TRIPLET_BYTES: usize = 3;
const NOISE_STRENGTH_KIND: u8 = 0x02;
const RINGING: u8 = 0x01;

fn counted_pairs(payload: &[u8]) -> Option<impl Iterator<Item = (u8, u8)>> {
    let (&count, pairs) = payload.split_first()?;
    if pairs.len() != usize::from(count) * PAIR_BYTES {
        return None;
    }
    let pairs = pairs.chunks_exact(PAIR_BYTES);
    Some(pairs.map(|pair| (pair[0], pair[1])))
}

pub(super) fn battery(payload: &[u8]) -> Option<Vec<(Part, Charge)>> {
    let cells = counted_pairs(payload)?.filter_map(|(part, level)| {
        let part = Part::of_wire(part)?;
        let percent = level & !CHARGING_BIT;
        let charge = Charge {
            percent,
            charging: level & CHARGING_BIT != 0,
        };
        (percent <= PERCENT_AT_MOST).then_some((part, charge))
    });
    Some(cells.collect())
}

pub(super) fn ring(payload: &[u8]) -> Option<Vec<(Part, bool)>> {
    let entries = counted_pairs(payload)?.filter_map(|(position, state)| {
        let part = Part::of_wire(position)?;
        Some((part, state == RINGING))
    });
    Some(entries.collect())
}

pub(super) fn noise(payload: &[u8]) -> Option<Heard> {
    if !payload.len().is_multiple_of(NOISE_TRIPLET_BYTES) {
        return None;
    }
    let value_of = |kind: u8| {
        let mut triplets = payload.chunks_exact(NOISE_TRIPLET_BYTES);
        triplets
            .find(|triplet| triplet[0] == kind)
            .map(|triplet| triplet[1])
    };
    let mode = NoiseMode::of_report(value_of(allowed::NOISE_MODE_KIND)?)?;
    let strength = value_of(NOISE_STRENGTH_KIND).and_then(Strength::of_wire);
    Some(Heard::Noise { mode, strength })
}

pub(super) fn firmware(payload: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(payload).ok()?;
    let printable = text.chars().all(|letter| letter.is_ascii_graphic());
    let fits = !text.is_empty() && text.len() <= FIRMWARE_CHARS_AT_MOST;
    (printable && fits).then(|| text.to_string())
}

#[cfg(test)]
mod tests;
