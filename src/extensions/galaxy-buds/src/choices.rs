use serde_json::Value;
use serde_json::json;

const UNNAMED_KEY: &str = "other";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub key: &'static str,
    pub name: &'static str,
}

pub(super) trait Worded: Copy {
    const UNNAMED: Choice;

    fn choice(self) -> Choice;
}

macro_rules! worded {
    ($kind:ident, $unnamed:literal {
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
            const UNNAMED: Choice = Choice {
                key: UNNAMED_KEY,
                name: $unnamed,
            };

            fn choice(self) -> Choice {
                match self {
                    $($kind::$variant => Choice { key: $key, name: $name }),+
                }
            }
        }
    };
    ($kind:ident, $unnamed:literal {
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

worded!(NoiseMode, "Other" {
    Off = 0, "off", "Off";
    Anc = 1, "anc", "Noise canceling";
    Ambient = 2, "ambient", "Ambient sound";
    Adaptive = 3, "adaptive", "Adaptive";
});

worded!(EqPreset, "Custom" {
    Normal = 0, "normal", "Normal";
    BassBoost = 1, "bass_boost", "Bass boost";
    Soft = 2, "soft", "Soft";
    Dynamic = 3, "dynamic", "Dynamic";
    Clear = 4, "clear", "Clear";
    TrebleBoost = 5, "treble_boost", "Treble boost";
});

worded!(HoldAction, "Other" {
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
pub(super) fn key_of<W: Worded>(held: Option<W>) -> &'static str {
    held.map_or(W::UNNAMED, W::choice).key
}

#[must_use]
pub(super) fn keys<W: Worded>(offered: &[W]) -> Vec<&'static str> {
    offered.iter().map(|worded| worded.choice().key).collect()
}

#[must_use]
pub(super) fn listed<W: Worded>(
    offered: &[W],
    held: impl IntoIterator<Item = Option<W>>,
) -> Vec<Value> {
    let mut choices: Vec<Choice> = offered.iter().copied().map(W::choice).collect();
    for value in held {
        let choice = value.map_or(W::UNNAMED, W::choice);
        if !choices.contains(&choice) {
            choices.push(choice);
        }
    }
    choices
        .into_iter()
        .map(|choice| json!({"key": choice.key, "name": choice.name}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names<W: Worded>(offered: &[W]) -> Vec<&'static str> {
        offered.iter().map(|worded| worded.choice().name).collect()
    }

    #[test]
    fn keys_and_wire_values_name_the_same_choices() {
        for &mode in NoiseMode::ALL {
            assert_eq!(NoiseMode::from_wire(mode.wire()), Some(mode));
            assert_eq!(NoiseMode::from_key(mode.choice().key), Some(mode));
        }
        assert_eq!(
            keys(EqPreset::ALL),
            [
                "normal",
                "bass_boost",
                "soft",
                "dynamic",
                "clear",
                "treble_boost"
            ]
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
        assert_eq!(
            listed(&offered, [Some(NoiseMode::Anc)]),
            [
                json!({"key": "off", "name": "Off"}),
                json!({"key": "anc", "name": "Noise canceling"}),
            ]
        );
        assert_eq!(
            listed(&offered, [Some(NoiseMode::Adaptive), None, None]),
            [
                json!({"key": "off", "name": "Off"}),
                json!({"key": "anc", "name": "Noise canceling"}),
                json!({"key": "adaptive", "name": "Adaptive"}),
                json!({"key": "other", "name": "Other"}),
            ]
        );
        assert_eq!(
            listed(EqPreset::ALL, [None]).last(),
            Some(&json!({"key": "other", "name": "Custom"}))
        );
        assert_eq!(key_of::<EqPreset>(None), "other");
        assert_eq!(key_of(Some(HoldAction::Noise)), "noise");
    }
}
