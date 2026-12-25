#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flag {
    VoiceDetect,
    SirenDetect,
    NoiseWithOneEarbud,
    AdjustSoundToFit,
    PauseMedia,
    InEarCalls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FlagWire {
    pub id: u8,
    pub on_is_zero: bool,
}

impl FlagWire {
    #[must_use]
    pub(super) fn byte(self, on: bool) -> u8 {
        u8::from(on != self.on_is_zero)
    }

    #[must_use]
    pub(super) fn is_on(self, byte: u8) -> bool {
        byte == self.byte(true)
    }
}

impl Flag {
    pub(super) const ALL: &'static [Flag] = &[
        Flag::VoiceDetect,
        Flag::SirenDetect,
        Flag::NoiseWithOneEarbud,
        Flag::AdjustSoundToFit,
        Flag::PauseMedia,
        Flag::InEarCalls,
    ];

    #[must_use]
    pub(super) fn wire(self) -> FlagWire {
        let (id, on_is_zero) = match self {
            Flag::VoiceDetect => (0x7a, false),
            Flag::SirenDetect => (0xde, false),
            Flag::NoiseWithOneEarbud => (0x6f, false),
            Flag::AdjustSoundToFit => (0xda, false),
            Flag::PauseMedia => (0x6c, false),
            Flag::InEarCalls => (0x6e, true),
        };
        FlagWire { id, on_is_zero }
    }

    #[must_use]
    pub(super) fn acknowledged_with_its_value(self) -> bool {
        self != Flag::AdjustSoundToFit
    }

    #[must_use]
    pub(super) fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    Flag(Flag),
    MediaControls,
    AnswerCalls,
    DeclineCalls,
}

impl Switch {
    pub(super) const ALL: &'static [Switch] = &[
        Switch::Flag(Flag::VoiceDetect),
        Switch::Flag(Flag::SirenDetect),
        Switch::Flag(Flag::NoiseWithOneEarbud),
        Switch::Flag(Flag::AdjustSoundToFit),
        Switch::Flag(Flag::PauseMedia),
        Switch::Flag(Flag::InEarCalls),
        Switch::MediaControls,
        Switch::AnswerCalls,
        Switch::DeclineCalls,
    ];

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Switch::Flag(Flag::VoiceDetect) => "voice_detect",
            Switch::Flag(Flag::SirenDetect) => "siren_detect",
            Switch::Flag(Flag::NoiseWithOneEarbud) => "noise_with_one_earbud",
            Switch::Flag(Flag::AdjustSoundToFit) => "adjust_sound_to_fit",
            Switch::Flag(Flag::PauseMedia) => "pause_media",
            Switch::Flag(Flag::InEarCalls) => "in_ear_calls",
            Switch::MediaControls => "media_controls",
            Switch::AnswerCalls => "answer_calls",
            Switch::DeclineCalls => "decline_calls",
        }
    }

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Switch> {
        let mut switches = Switch::ALL.iter().copied();
        switches.find(|switch| switch.word() == word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forbidden;

    #[test]
    fn every_switch_is_found_again_by_its_word() {
        for &switch in Switch::ALL {
            assert_eq!(Switch::from_word(switch.word()), Some(switch));
        }
        assert_eq!(Switch::from_word("noise"), None);
    }

    #[test]
    fn every_flag_has_its_own_id_and_none_that_is_never_sent() {
        for (at, flag) in Flag::ALL.iter().enumerate() {
            assert_eq!(flag.index(), at);
            for other in &Flag::ALL[at + 1..] {
                assert_ne!(flag.wire().id, other.wire().id);
            }
            assert!(!forbidden::never_sent(flag.wire().id), "{flag:?}");
        }
    }

    #[test]
    fn in_ear_detection_for_calls_is_on_at_zero_and_the_others_at_one() {
        for &flag in Flag::ALL {
            let wire = flag.wire();
            let on = u8::from(flag != Flag::InEarCalls);
            assert_eq!(wire.byte(true), on, "{flag:?}");
            assert_eq!(wire.byte(false), 1 - on, "{flag:?}");
            assert!(wire.is_on(on));
            assert!(!wire.is_on(1 - on));
            assert!(!wire.is_on(0xff));
        }
    }
}
