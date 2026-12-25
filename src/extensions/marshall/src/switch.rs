use super::characteristic::Characteristic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    Stack,
    NightMode,
    TouchLock,
}

impl Switch {
    pub(super) const ALL: [Switch; 3] = [Switch::Stack, Switch::NightMode, Switch::TouchLock];

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Switch::Stack => "stack",
            Switch::NightMode => "night_mode",
            Switch::TouchLock => "touch_lock",
        }
    }

    #[must_use]
    pub(super) fn characteristic(self) -> Characteristic {
        match self {
            Switch::Stack => Characteristic::Stack,
            Switch::NightMode => Characteristic::NightMode,
            Switch::TouchLock => Characteristic::TouchLock,
        }
    }

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Switch> {
        let mut switches = Switch::ALL.into_iter();
        switches.find(|switch| switch.word() == word)
    }
}
