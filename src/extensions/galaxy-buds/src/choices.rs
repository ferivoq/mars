use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Held;
use serde_json::Value;

const CUSTOM: Held<'static> = Held::Named {
    key: "other",
    name: "Custom",
};

pub(super) trait Worded: Copy {
    const UNNAMED: Held<'static>;

    fn key(self) -> &'static str;

    fn name(self) -> &'static str;
}

macro_rules! worded {
    ($kind:ident, $unnamed:path {
        $($variant:ident = $key:literal, $name:literal;)+
    }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum $kind {
            $($variant),+
        }

        impl $kind {
            #[must_use]
            pub(super) fn from_key(key: &str) -> Option<$kind> {
                match key {
                    $($key => Some($kind::$variant),)+
                    _ => None,
                }
            }
        }

        impl Worded for $kind {
            const UNNAMED: Held<'static> = $unnamed;

            fn key(self) -> &'static str {
                match self {
                    $($kind::$variant => $key),+
                }
            }

            fn name(self) -> &'static str {
                match self {
                    $($kind::$variant => $name),+
                }
            }
        }
    };
    ($kind:ident, $unnamed:path {
        $($variant:ident = $wire:literal, $key:literal, $name:literal;)+
    }) => {
        worded!($kind, $unnamed {
            $($variant = $key, $name;)+
        });

        impl $kind {
            pub(super) const ALL: &'static [$kind] = &[$($kind::$variant),+];

            #[must_use]
            pub(super) fn wire(self) -> u8 {
                match self {
                    $($kind::$variant => $wire),+
                }
            }

            #[must_use]
            pub(super) fn from_wire(wire: u8) -> Option<$kind> {
                match wire {
                    $($wire => Some($kind::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

worded!(NoiseMode, Held::Unnamed {
    Off = 0, "off", "Off";
    Anc = 1, "anc", "Noise canceling";
    Ambient = 2, "ambient", "Ambient sound";
    Adaptive = 3, "adaptive", "Adaptive";
});

worded!(EqPreset, CUSTOM {
    Normal = 0, "normal", "Normal";
    BassBoost = 1, "bass_boost", "Bass boost";
    Soft = 2, "soft", "Soft";
    Dynamic = 3, "dynamic", "Dynamic";
    Clear = 4, "clear", "Clear";
    TrebleBoost = 5, "treble_boost", "Treble boost";
});

worded!(HoldAction, Held::Unnamed {
    VoiceAssistant = "voice_assistant", "Voice assistant";
    Noise = "noise", "Noise control";
    Volume = "volume", "Volume";
    Spotify = "spotify", "Spotify";
});

impl NoiseMode {
    #[must_use]
    pub(super) fn cycle_bit(self) -> u8 {
        match self {
            NoiseMode::Ambient => 0x01,
            NoiseMode::Adaptive => 0x02,
            NoiseMode::Off => 0x04,
            NoiseMode::Anc => 0x08,
        }
    }
}

#[must_use]
pub(super) fn keys<W: Worded>(offered: &[W]) -> String {
    choices::keys(offered.iter().copied().map(W::key))
}

#[must_use]
pub(super) fn options<W: Worded>(offered: &[W]) -> Vec<Value> {
    let offered = offered.iter();
    offered
        .map(|worded| choices::option(worded.key(), worded.name()))
        .collect()
}

#[must_use]
#[expect(
    clippy::option_option,
    reason = "the outer None is a value the buds have not reported, the inner one a reported value with no name"
)]
pub(super) fn view<W: Worded>(offered: &[W], held: Option<Option<W>>) -> Value {
    let held = match held {
        None => Held::Unreported,
        Some(None) => W::UNNAMED,
        Some(Some(worded)) => Held::Named {
            key: worded.key(),
            name: worded.name(),
        },
    };
    let offered = offered.iter();
    choices::view(offered.map(|worded| (worded.key(), worded.name())), held)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn names<W: Worded>(offered: &[W]) -> Vec<&'static str> {
        offered.iter().map(|worded| worded.name()).collect()
    }

    #[test]
    fn keys_and_wire_values_name_the_same_choices() {
        for &mode in NoiseMode::ALL {
            assert_eq!(NoiseMode::from_wire(mode.wire()), Some(mode));
            assert_eq!(NoiseMode::from_key(mode.key()), Some(mode));
        }
        assert_eq!(
            keys(EqPreset::ALL),
            "normal, bass_boost, soft, dynamic, clear, treble_boost"
        );
        assert_eq!(EqPreset::from_wire(6), None);
        assert_eq!(HoldAction::from_key("spotify"), Some(HoldAction::Spotify));
        assert_eq!(HoldAction::from_key("other"), None);
    }

    #[test]
    fn each_noise_mode_has_its_own_bit_in_a_cycle_mask() {
        let modes = NoiseMode::ALL.iter().copied();
        let bits: Vec<u8> = modes.map(NoiseMode::cycle_bit).collect();
        assert_eq!(bits, [0x04, 0x08, 0x01, 0x02]);
    }

    #[test]
    fn every_choice_has_its_sentence_case_name() {
        assert_eq!(
            names(NoiseMode::ALL),
            ["Off", "Noise canceling", "Ambient sound", "Adaptive"]
        );
        assert_eq!(
            names(EqPreset::ALL),
            [
                "Normal",
                "Bass boost",
                "Soft",
                "Dynamic",
                "Clear",
                "Treble boost"
            ]
        );
        let hold_actions = [
            HoldAction::VoiceAssistant,
            HoldAction::Noise,
            HoldAction::Volume,
            HoldAction::Spotify,
        ];
        assert_eq!(
            names(&hold_actions),
            ["Voice assistant", "Noise control", "Volume", "Spotify"]
        );
    }

    #[test]
    fn a_held_value_outside_the_offered_ones_is_listed_after_them() {
        let offered = [NoiseMode::Off, NoiseMode::Anc];
        let off = json!({"key": "off", "name": "Off"});
        let anc = json!({"key": "anc", "name": "Noise canceling"});
        assert_eq!(options(&offered), [off.clone(), anc.clone()]);
        assert_eq!(
            view(&offered, None),
            json!({"chosen": null, "options": [off, anc]})
        );
        assert_eq!(
            view(&offered, Some(Some(NoiseMode::Anc))),
            json!({"chosen": "anc", "options": [off, anc]})
        );
        let adaptive = json!({"key": "adaptive", "name": "Adaptive"});
        assert_eq!(
            view(&offered, Some(Some(NoiseMode::Adaptive))),
            json!({"chosen": "adaptive", "options": [off, anc, adaptive]})
        );
        let other = json!({"key": "other", "name": "Other"});
        assert_eq!(
            view(&offered, Some(None)),
            json!({"chosen": "other", "options": [off, anc, other]})
        );
    }

    #[test]
    fn an_equaliser_preset_without_a_key_is_other_named_custom() {
        let held = view(EqPreset::ALL, Some(None));
        assert_eq!(held["chosen"], "other");
        let custom = json!({"key": "other", "name": "Custom"});
        assert_eq!(held["options"][EqPreset::ALL.len()], custom);
    }
}
