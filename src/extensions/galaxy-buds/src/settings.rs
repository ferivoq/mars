use super::choices::EqPreset;
use super::choices::NoiseMode;
use super::gestures::Gesture;
use super::gestures::Gestures;
use super::status_layout::Field;
use super::status_layout::StatusLayout;
use super::switch::Flag;
use super::switch::Switch;

const NOISE: u8 = 0x78;
const NOISE_CYCLE: u8 = 0x79;
const ANC_LEVEL: u8 = 0x83;
const AMBIENT_LEVEL: u8 = 0x84;
const EQUALIZER: u8 = 0x86;
const BALANCE: u8 = 0x8f;
const GESTURES: u8 = 0x90;
const TOUCH_HOLD: u8 = 0x92;

const EQUALIZER_IN_STATUS: usize = 9;
const TOUCH_HOLD_IN_STATUS: usize = 11;
const NOISE_IN_STATUS: usize = 12;

const NIBBLE_BITS: u32 = 4;
const LOW_NIBBLE: u8 = 0x0f;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
}

impl Side {
    #[must_use]
    pub(super) fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    pub left: u8,
    pub right: u8,
}

impl Sides {
    #[must_use]
    pub(super) fn of_nibbles(byte: u8) -> Sides {
        Sides {
            left: byte >> NIBBLE_BITS,
            right: byte & LOW_NIBBLE,
        }
    }

    #[must_use]
    pub(super) fn both(value: u8) -> Sides {
        Sides {
            left: value,
            right: value,
        }
    }

    fn first_two(values: &[u8]) -> Option<Sides> {
        let &[left, right] = values.first_chunk()?;
        Some(Sides { left, right })
    }

    #[must_use]
    pub(super) fn on(self, side: Side) -> u8 {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }

    #[must_use]
    pub(super) fn with(self, side: Side, value: u8) -> Sides {
        match side {
            Side::Left => Sides {
                left: value,
                ..self
            },
            Side::Right => Sides {
                right: value,
                ..self
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Flags([Option<bool>; Flag::ALL.len()]);

impl Flags {
    fn in_status(payload: &[u8], layout: StatusLayout) -> Flags {
        let mut flags = Flags::default();
        for &flag in Flag::ALL {
            let byte = layout.byte(payload, Field::Flag(flag));
            flags.0[flag.index()] = byte.map(|byte| flag.wire().is_on(byte));
        }
        flags
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Settings {
    pub noise: Option<NoiseMode>,
    pub ambient_level: Option<u8>,
    pub anc_level: Option<u8>,
    pub balance: Option<u8>,
    pub equalizer: Option<EqPreset>,
    pub touch_hold: Sides,
    pub noise_cycle: Option<Sides>,
    gestures: Option<Gestures>,
    flags: Flags,
}

impl Settings {
    #[must_use]
    pub(super) fn in_extended_status(payload: &[u8], layout: StatusLayout) -> Option<Settings> {
        let head = |at: usize| payload.get(at).copied();
        let placed = |field: Field| layout.byte(payload, field);
        Some(Settings {
            noise: NoiseMode::from_wire(head(NOISE_IN_STATUS)?),
            ambient_level: placed(Field::AmbientLevel),
            anc_level: placed(Field::AncLevel),
            balance: placed(Field::Balance),
            equalizer: EqPreset::from_wire(head(EQUALIZER_IN_STATUS)?),
            touch_hold: Sides::of_nibbles(head(TOUCH_HOLD_IN_STATUS)?),
            noise_cycle: placed(Field::NoiseCycle).map(Sides::of_nibbles),
            gestures: placed(Field::Gestures).map(Gestures::in_status),
            flags: Flags::in_status(payload, layout),
        })
    }

    #[must_use]
    pub(super) fn switch(&self, switch: Switch) -> Option<bool> {
        let gesture = match switch {
            Switch::Flag(flag) => return self.flags.0[flag.index()],
            Switch::MediaControls => Gesture::Media,
            Switch::AnswerCalls => Gesture::AnswerCalls,
            Switch::DeclineCalls => Gesture::DeclineCalls,
        };
        Some(self.gestures?.has(gesture))
    }

    #[must_use]
    pub(super) fn switched(&self, switch: Switch, on: bool) -> Option<Setting> {
        self.switch(switch)?;
        let gesture = match switch {
            Switch::Flag(flag) => return Some(Setting::Flag { flag, on }),
            Switch::MediaControls => Gesture::Media,
            Switch::AnswerCalls => Gesture::AnswerCalls,
            Switch::DeclineCalls => Gesture::DeclineCalls,
        };
        Some(Setting::Gestures(self.gestures?.with(gesture, on)))
    }

    pub(super) fn hold(&mut self, setting: Setting) {
        match setting {
            Setting::Noise(mode) => self.noise = Some(mode),
            Setting::AmbientLevel(level) => self.ambient_level = Some(level),
            Setting::AncLevel(level) => self.anc_level = Some(level),
            Setting::Balance(balance) => self.balance = Some(balance),
            Setting::Equalizer(preset) => self.equalizer = Some(preset),
            Setting::TouchHold { actions, .. } => self.touch_hold = actions,
            Setting::NoiseCycle(modes) => self.noise_cycle = Some(modes),
            Setting::Gestures(gestures) => self.gestures = Some(gestures),
            Setting::Flag { flag, on } => self.flags.0[flag.index()] = Some(on),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    Noise(NoiseMode),
    AmbientLevel(u8),
    AncLevel(u8),
    Balance(u8),
    Equalizer(EqPreset),
    TouchHold {
        actions: Sides,
        assistants: Option<Sides>,
    },
    NoiseCycle(Sides),
    Gestures(Gestures),
    Flag {
        flag: Flag,
        on: bool,
    },
}

impl Setting {
    #[must_use]
    pub(super) fn id(self) -> u8 {
        match self {
            Setting::Noise(_) => NOISE,
            Setting::AmbientLevel(_) => AMBIENT_LEVEL,
            Setting::AncLevel(_) => ANC_LEVEL,
            Setting::Balance(_) => BALANCE,
            Setting::Equalizer(_) => EQUALIZER,
            Setting::TouchHold { .. } => TOUCH_HOLD,
            Setting::NoiseCycle(_) => NOISE_CYCLE,
            Setting::Gestures(_) => GESTURES,
            Setting::Flag { flag, .. } => flag.wire().id,
        }
    }

    #[must_use]
    pub(super) fn payload(self) -> Vec<u8> {
        match self {
            Setting::Noise(mode) => vec![mode.wire()],
            Setting::AmbientLevel(level) | Setting::AncLevel(level) | Setting::Balance(level) => {
                vec![level]
            }
            Setting::Equalizer(preset) => vec![preset.wire()],
            Setting::TouchHold {
                actions,
                assistants: None,
            } => vec![actions.left, actions.right],
            Setting::TouchHold {
                actions,
                assistants: Some(assistants),
            } => vec![
                actions.left,
                actions.right,
                assistants.left,
                assistants.right,
            ],
            Setting::NoiseCycle(modes) => vec![modes.left, modes.right],
            Setting::Gestures(gestures) => gestures.as_set(),
            Setting::Flag { flag, on } => vec![flag.wire().byte(on)],
        }
    }

    #[must_use]
    pub(super) fn acknowledged(payload: &[u8]) -> Option<Setting> {
        let (&id, values) = payload.split_first()?;
        let value = values.first().copied();
        match id {
            AMBIENT_LEVEL => value.map(Setting::AmbientLevel),
            ANC_LEVEL => value.map(Setting::AncLevel),
            BALANCE => value.map(Setting::Balance),
            EQUALIZER => value.and_then(EqPreset::from_wire).map(Setting::Equalizer),
            TOUCH_HOLD => Some(Setting::TouchHold {
                actions: Sides::first_two(values)?,
                assistants: values.get(2..).and_then(Sides::first_two),
            }),
            GESTURES => Gestures::acknowledged(values).map(Setting::Gestures),
            _ => flag_acknowledged(id, value?),
        }
    }
}

fn flag_acknowledged(id: u8, value: u8) -> Option<Setting> {
    let mut flags = Flag::ALL.iter().copied();
    let flag = flags.find(|flag| flag.wire().id == id && flag.acknowledged_with_its_value())?;
    let on = flag.wire().is_on(value);
    Some(Setting::Flag { flag, on })
}

#[cfg(test)]
mod tests;
