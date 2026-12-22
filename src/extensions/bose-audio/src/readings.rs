use super::frame::Address;

mod modes;
mod settings;

pub(super) use modes::Slot;
pub(super) use settings::Anr;
pub(super) use settings::Cnc;
pub(super) use settings::Multipoint;
pub(super) use settings::Prompts;
pub(super) use settings::Shortcut;

const FULL: u8 = 100;
const PART_BYTES: usize = 4;
const NO_SECOND_LEVEL: [u8; 2] = [0xff, 0xff];
const RIGHT_BUD: u8 = 1;
const LEFT_BUD: u8 = 2;
const CASE: u8 = 3;
const BOTH_BUDS: u8 = 4;
const BANDS: usize = 3;
const BAND_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Battery {
    pub single: Option<u8>,
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
}

impl Battery {
    fn of(payload: &[u8]) -> Option<Battery> {
        let parts = payload.chunks_exact(PART_BYTES);
        let in_parts = !payload.is_empty()
            && parts.remainder().is_empty()
            && parts.clone().all(|part| {
                part[1..3] == NO_SECOND_LEVEL && (RIGHT_BUD..=BOTH_BUDS).contains(&part[3])
            });
        if !in_parts {
            return Some(Battery {
                single: Some(percent(*payload.first()?)?),
                ..Battery::default()
            });
        }
        let level_of = |component: u8| {
            let mut parts = parts.clone();
            let part = parts.find(|part| part[3] == component)?;
            percent(part[0])
        };
        Some(Battery {
            single: None,
            left: level_of(LEFT_BUD),
            right: level_of(RIGHT_BUD),
            case: level_of(CASE),
        })
    }
}

fn percent(level: u8) -> Option<u8> {
    (level <= FULL).then_some(level)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Band {
    Bass,
    Mid,
    Treble,
}

impl Band {
    pub(super) const ALL: [Band; BANDS] = [Band::Bass, Band::Mid, Band::Treble];

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            Band::Bass => 0,
            Band::Mid => 1,
            Band::Treble => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BandLevel {
    pub band: u8,
    pub least: i8,
    pub most: i8,
    pub current: i8,
}

impl BandLevel {
    fn all_in(payload: &[u8]) -> Option<Vec<BandLevel>> {
        let bands = payload.chunks_exact(BAND_BYTES);
        if payload.is_empty() || !bands.remainder().is_empty() {
            return None;
        }
        let signed = |byte: u8| i8::from_le_bytes([byte]);
        let levels = bands.map(|band| BandLevel {
            band: band[3],
            least: signed(band[0]),
            most: signed(band[1]),
            current: signed(band[2]),
        });
        Some(levels.collect())
    }

    #[must_use]
    pub(super) fn centred(self) -> bool {
        self.most > 0 && self.least.checked_neg() == Some(self.most)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Readings {
    pub battery: Battery,
    pub firmware: Option<String>,
    pub mode: Option<u8>,
    pub slots: Vec<Slot>,
    pub cnc: Option<Cnc>,
    pub anr: Option<Anr>,
    pub eq: Vec<BandLevel>,
    pub multipoint: Option<Multipoint>,
    pub self_voice: Option<u8>,
    pub auto_off: Option<u16>,
    pub shortcut: Option<Shortcut>,
    pub prompts: Option<Prompts>,
}

impl Readings {
    pub(super) fn take(&mut self, address: Address, payload: &[u8]) {
        match address {
            Address::BATTERY => self.battery = Battery::of(payload).unwrap_or_default(),
            Address::FIRMWARE => self.firmware = settings::text(payload),
            Address::CURRENT_MODE => self.mode = payload.first().copied(),
            Address::MODE_CONFIG => self.take_slot(payload),
            Address::CNC => self.cnc = Cnc::of(payload),
            Address::ANR => self.anr = Anr::of(payload),
            Address::EQ => self.eq = BandLevel::all_in(payload).unwrap_or_default(),
            Address::MULTIPOINT => self.multipoint = Multipoint::of(payload),
            Address::SELF_VOICE => self.self_voice = payload.get(1).copied(),
            Address::AUTO_OFF => self.auto_off = settings::minutes(payload),
            Address::SHORTCUT => self.shortcut = Shortcut::of(payload),
            Address::PROMPTS => self.prompts = Prompts::of(payload),
            _ => {}
        }
    }

    fn take_slot(&mut self, payload: &[u8]) {
        let Some(index) = payload.first().copied() else {
            return;
        };
        self.slots.retain(|slot| slot.index != index);
        if let Some(slot) = Slot::offered(payload) {
            self.slots.push(slot);
            self.slots.sort_by_key(|slot| slot.index);
        }
    }

    #[must_use]
    pub(super) fn band(&self, band: Band) -> Option<BandLevel> {
        let mut levels = self.eq.iter().copied();
        levels.find(|level| level.band == band.wire())
    }
}

#[cfg(test)]
mod tests;
