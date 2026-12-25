use mars_ext_accessory::Operation;

use super::characteristic::Characteristic;
use super::custom_eq;
use super::equalizer;
use super::noise;
use super::pick;
use super::placement::PLACEMENTS;
use super::preservation;
use super::tone::TONES;
use super::two_band;

#[must_use]
pub(super) fn writable(characteristic: Characteristic, value: &[u8]) -> bool {
    match characteristic {
        Characteristic::Tone => pick::legal(TONES, value),
        Characteristic::Noise => pick::legal(noise::MODES, value),
        Characteristic::Placement => pick::legal(PLACEMENTS, value),
        Characteristic::Preservation => pick::legal(preservation::LEVELS, value),
        Characteristic::Stack | Characteristic::NightMode | Characteristic::TouchLock => {
            pick::flag(value).is_some()
        }
        Characteristic::Transparency | Characteristic::Cancelling => {
            pick::level(value, noise::HIGHEST_LEVEL).is_some()
        }
        Characteristic::TwoBand => two_band::legal(value),
        Characteristic::Equalizer => equalizer::legal(value),
        Characteristic::CustomEq => custom_eq::legal(value),
        Characteristic::Battery
        | Characteristic::RightBattery
        | Characteristic::LeftBattery
        | Characteristic::CaseBattery
        | Characteristic::Firmware
        | Characteristic::Model => false,
    }
}

#[must_use]
pub(super) fn never_sent(operation: &Operation) -> bool {
    match operation {
        Operation::Read(uuid) => Characteristic::by_uuid(uuid).is_none(),
        Operation::Write {
            characteristic,
            value,
        } => {
            let named = Characteristic::by_uuid(characteristic);
            !named.is_some_and(|named| writable(named, value))
        }
    }
}

#[cfg(test)]
mod tests;
