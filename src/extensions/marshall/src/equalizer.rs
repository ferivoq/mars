use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;

pub(super) const CUSTOM: u8 = 1;
const FLAT: u8 = 0;
const SECOND_SCHEME: u8 = 0xff;
const SLOTS_AT_MOST: usize = 3;
const FIRST_SCHEME_BYTES: usize = 3;
const SECOND_SCHEME_HEAD: usize = 5;
const HAS_CUSTOM: u8 = 1;
const PICK_SLOT: u8 = 0;
const SET_PRESET: u8 = 1;

const GENRES: &[Choice<u8>] = &[
    Choice::new(FLAT, "flat", "Flat"),
    Choice::new(2, "rock", "Rock"),
    Choice::new(3, "metal", "Metal"),
    Choice::new(4, "pop", "Pop"),
    Choice::new(5, "hip_hop", "Hip-hop"),
    Choice::new(6, "electronic", "Electronic"),
    Choice::new(7, "jazz", "Jazz"),
    Choice::new(CUSTOM, "custom", "Custom"),
];

const BOOSTS: &[Choice<u8>] = &[
    Choice::new(FLAT, "flat", "Flat"),
    Choice::new(2, "bass_boost", "Bass boost"),
    Choice::new(3, "mid_boost", "Mid boost"),
    Choice::new(4, "treble_boost", "Treble boost"),
    Choice::new(5, "mid_reduction", "Mid reduction"),
    Choice::new(CUSTOM, "custom", "Custom"),
];

pub(super) const SLOTS: &[Choice<u8>] = &[
    Choice::new(0, "1", "Equalizer 1"),
    Choice::new(1, "2", "Equalizer 2"),
    Choice::new(2, "3", "Equalizer 3"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scheme {
    First,
    Second,
}

impl Scheme {
    fn active_at(self) -> usize {
        match self {
            Scheme::First => 0,
            Scheme::Second => 2,
        }
    }

    fn preset_at(self, slot: u8) -> Option<usize> {
        let slot = usize::from(slot);
        match self {
            Scheme::First => (slot > 0).then_some(slot),
            Scheme::Second => Some(SECOND_SCHEME_HEAD + slot),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Equalizer {
    scheme: Scheme,
    pub presets: &'static [Choice<u8>],
    pub offers_custom: bool,
    pub slot_count: u8,
    pub active: u8,
    pub preset: u8,
}

impl Equalizer {
    #[must_use]
    pub(super) fn read(value: &[u8]) -> Option<Equalizer> {
        match *value.first()? {
            SECOND_SCHEME => second_scheme(value),
            0..=2 if value.len() == FIRST_SCHEME_BYTES => first_scheme(value),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn takes_a_preset(self) -> bool {
        self.scheme.preset_at(self.active).is_some()
    }

    #[must_use]
    pub(super) fn is_custom(self) -> bool {
        self.preset == CUSTOM
    }

    #[must_use]
    pub(super) fn offers(self, preset: &Choice<u8>) -> bool {
        preset.wire != CUSTOM || self.offers_custom
    }

    #[must_use]
    pub(super) fn has_slot(self, slot: &Choice<u8>) -> bool {
        slot.wire < self.slot_count
    }

    #[must_use]
    pub(super) fn to_set(self, preset: u8) -> [u8; 3] {
        [SET_PRESET, self.active, preset]
    }
}

#[must_use]
pub(super) fn to_pick(slot: u8) -> [u8; 2] {
    [PICK_SLOT, slot]
}

fn first_scheme(value: &[u8]) -> Option<Equalizer> {
    let &[active, second, third] = value else {
        return None;
    };
    let presets = [FLAT, second, third];
    Some(Equalizer {
        scheme: Scheme::First,
        presets: GENRES,
        offers_custom: true,
        slot_count: 3,
        active,
        preset: *presets.get(usize::from(active))?,
    })
}

fn second_scheme(value: &[u8]) -> Option<Equalizer> {
    let &[_, slot_count, active, list, flags, ref slots @ ..] = value else {
        return None;
    };
    let fits = (1..=SLOTS_AT_MOST).contains(&usize::from(slot_count)) && active < slot_count;
    let slots = slots.get(..usize::from(slot_count))?;
    let presets = match list {
        0 => GENRES,
        1 => BOOSTS,
        _ => return None,
    };
    fits.then_some(Equalizer {
        scheme: Scheme::Second,
        presets,
        offers_custom: flags & HAS_CUSTOM != 0,
        slot_count,
        active,
        preset: *slots.get(usize::from(active))?,
    })
}

#[must_use]
pub(super) fn after(value: &[u8], written: &[u8]) -> Option<Vec<u8>> {
    let scheme = Equalizer::read(value)?.scheme;
    let mut value = value.to_vec();
    match *written {
        [PICK_SLOT, slot] => *value.get_mut(scheme.active_at())? = slot,
        [SET_PRESET, slot, preset] => *value.get_mut(scheme.preset_at(slot)?)? = preset,
        _ => return None,
    }
    Some(value)
}

#[must_use]
pub(super) fn legal(written: &[u8]) -> bool {
    let known = |preset| {
        [GENRES, BOOSTS]
            .iter()
            .any(|list| choices::by_wire(list, preset).is_some())
    };
    match *written {
        [PICK_SLOT, slot] => choices::by_wire(SLOTS, slot).is_some(),
        [SET_PRESET, slot, preset] => choices::by_wire(SLOTS, slot).is_some() && known(preset),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
