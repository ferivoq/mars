use super::command;
use super::frame::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flag {
    TouchTone,
    WearDetection,
    WearingTone,
}

impl Flag {
    pub(super) const ALL: &'static [Flag] =
        &[Flag::TouchTone, Flag::WearDetection, Flag::WearingTone];

    #[must_use]
    pub(super) fn command(self) -> Command {
        match self {
            Flag::TouchTone => command::SET_TOUCH_TONE,
            Flag::WearDetection => command::SET_WEAR_DETECTION,
            Flag::WearingTone => command::SET_WEARING_TONE,
        }
    }

    #[must_use]
    pub(super) fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModeSwitch {
    AdaptiveAnc,
    WindNoise,
    VocalMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    Mode(ModeSwitch),
    Flag(Flag),
}

impl Switch {
    pub(super) const ALL: &'static [Switch] = &[
        Switch::Mode(ModeSwitch::AdaptiveAnc),
        Switch::Mode(ModeSwitch::WindNoise),
        Switch::Mode(ModeSwitch::VocalMode),
        Switch::Flag(Flag::TouchTone),
        Switch::Flag(Flag::WearDetection),
        Switch::Flag(Flag::WearingTone),
    ];

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Switch::Mode(ModeSwitch::AdaptiveAnc) => "adaptive_anc",
            Switch::Mode(ModeSwitch::WindNoise) => "wind_noise",
            Switch::Mode(ModeSwitch::VocalMode) => "vocal_mode",
            Switch::Flag(Flag::TouchTone) => "touch_tone",
            Switch::Flag(Flag::WearDetection) => "wear_detection",
            Switch::Flag(Flag::WearingTone) => "wearing_tone",
        }
    }

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Switch> {
        let mut switches = Switch::ALL.iter().copied();
        switches.find(|switch| switch.word() == word)
    }
}
