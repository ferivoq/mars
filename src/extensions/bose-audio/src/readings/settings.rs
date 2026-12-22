const CNC_ON_BIT: u8 = 0x01;
const CNC_SWITCH_LOCKED_BIT: u8 = 0x02;
const MULTIPOINT_ON_BIT: u8 = 0x01;
const MULTIPOINT_SUPPORTED_BIT: u8 = 0x02;
const MULTIPOINT_CAN_TURN_OFF_BIT: u8 = 0x04;
const PROMPTS_TOGGLEABLE_BIT: u8 = 0x80;
const PROMPTS_ON_BIT: u8 = 0x20;
const LANGUAGE_BITS: u8 = 0x1f;
const SHORTCUT_HEAD_BYTES: usize = 3;
const MASK_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cnc {
    pub steps: u8,
    pub step: u8,
    pub on: bool,
    pub switchable: bool,
}

impl Cnc {
    pub(super) fn of(payload: &[u8]) -> Option<Cnc> {
        let [steps, step, flags] = payload.first_chunk().copied()?;
        Some(Cnc {
            steps,
            step,
            on: flags & CNC_ON_BIT != 0,
            switchable: flags & CNC_SWITCH_LOCKED_BIT == 0,
        })
    }

    #[must_use]
    pub(crate) fn most(self) -> Option<u8> {
        self.steps.checked_sub(1).filter(|most| *most > 0)
    }

    #[must_use]
    pub(crate) fn level(self) -> Option<u8> {
        self.most()?.checked_sub(self.step)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Anr {
    pub value: u8,
    pub accepted: u8,
}

impl Anr {
    pub(super) fn of(payload: &[u8]) -> Option<Anr> {
        let [value, accepted] = payload.first_chunk().copied()?;
        Some(Anr { value, accepted })
    }

    #[must_use]
    pub(crate) fn accepts(self, value: u8) -> bool {
        mask_has(u32::from(self.accepted), value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Multipoint {
    pub on: bool,
    pub switchable: bool,
}

impl Multipoint {
    pub(super) fn of(payload: &[u8]) -> Option<Multipoint> {
        let bits = *payload.first()?;
        let both = MULTIPOINT_SUPPORTED_BIT | MULTIPOINT_CAN_TURN_OFF_BIT;
        Some(Multipoint {
            on: bits & MULTIPOINT_ON_BIT != 0,
            switchable: bits & both == both,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prompts {
    pub toggleable: bool,
    pub on: bool,
    pub language: u8,
    pub languages: u32,
}

impl Prompts {
    pub(super) fn of(payload: &[u8]) -> Option<Prompts> {
        let (state, rest) = payload.split_first()?;
        let languages = rest.first_chunk::<MASK_BYTES>().copied();
        Some(Prompts {
            toggleable: state & PROMPTS_TOGGLEABLE_BIT != 0,
            on: state & PROMPTS_ON_BIT != 0,
            language: state & LANGUAGE_BITS,
            languages: languages.map_or(0, u32::from_be_bytes),
        })
    }

    #[must_use]
    pub(crate) fn speaks(self, language: u8) -> bool {
        mask_has(self.languages, language)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub button: u8,
    pub event: u8,
    pub action: u8,
    pub supported: u32,
    pub unavailable: u32,
}

impl Shortcut {
    pub(super) fn of(payload: &[u8]) -> Option<Shortcut> {
        let ([button, event, action], masks) = payload.split_first_chunk().map(copied_head)?;
        let (supported, unavailable) = match masks.len() {
            1..=MASK_BYTES => (masks, &[][..]),
            both if both == 2 * MASK_BYTES => masks.split_at(MASK_BYTES),
            _ => (&[][..], &[][..]),
        };
        Some(Shortcut {
            button,
            event,
            action,
            supported: big_endian(supported),
            unavailable: big_endian(unavailable),
        })
    }

    #[must_use]
    pub(crate) fn offers(self, action: u8) -> bool {
        mask_has(self.supported, action) && !mask_has(self.unavailable, action)
    }
}

fn copied_head<'a>(
    (head, rest): (&[u8; SHORTCUT_HEAD_BYTES], &'a [u8]),
) -> ([u8; SHORTCUT_HEAD_BYTES], &'a [u8]) {
    (*head, rest)
}

fn big_endian(bytes: &[u8]) -> u32 {
    let bytes = bytes.iter();
    bytes.fold(0, |value, byte| (value << 8) | u32::from(*byte))
}

fn mask_has(mask: u32, bit: u8) -> bool {
    1_u32
        .checked_shl(u32::from(bit))
        .is_some_and(|bit| mask & bit != 0)
}

pub(super) fn text(payload: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(payload).ok()?;
    let printable = !text.is_empty() && text.chars().all(|letter| letter.is_ascii_graphic());
    printable.then(|| text.to_string())
}

pub(super) fn minutes(payload: &[u8]) -> Option<u16> {
    match *payload {
        [minutes] => Some(u16::from(minutes)),
        [low, high] => Some(u16::from_le_bytes([low, high])),
        _ => None,
    }
}
