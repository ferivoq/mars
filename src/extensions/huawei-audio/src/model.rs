use std::time::Duration;

use mars_ext_accessory::choices::Choice;

use super::gesture::Gesture;
use super::gesture::Sides;
use super::request::Read;
use super::switch::Switch;

const GENERAL: Choice<u8> = Choice::new(0, "general", "General");
const COZY: Choice<u8> = Choice::new(1, "cozy", "Cozy");
const ULTRA: Choice<u8> = Choice::new(2, "ultra", "Ultra");
const DYNAMIC: Choice<u8> = Choice::new(3, "dynamic", "Dynamic");
const THREE_LEVELS: &[Choice<u8>] = &[COZY, GENERAL, ULTRA];
const FOUR_LEVELS: &[Choice<u8>] = &[DYNAMIC, COZY, GENERAL, ULTRA];
const VOICE_BOOST: &[Choice<u8>] = &[
    Choice::new(2, "normal", "Normal"),
    Choice::new(1, "voice_boost", "Boost voices"),
];
const PRESETS: &[Choice<u8>] = &[
    Choice::new(1, "default", "Default"),
    Choice::new(2, "bass_boost", "Bass boost"),
    Choice::new(3, "treble_boost", "Treble boost"),
    Choice::new(9, "voices", "Voices"),
];
const PRESETS_AGREED_ON_NEWER_MODELS: &[Choice<u8>] = &[
    Choice::new(5, "default", "Default"),
    Choice::new(9, "voices", "Voices"),
];
const EVERY_SWITCH: &[Switch] = &[Switch::LowLatency, Switch::SoundQuality, Switch::AutoPause];
const EVERY_GESTURE: &[(Gesture, Sides)] = &[
    (Gesture::DoubleTap, Sides::LeftAndRight),
    (Gesture::TripleTap, Sides::LeftAndRight),
    (Gesture::LongTap, Sides::LeftAndRight),
    (Gesture::NoiseCycle, Sides::LeftAndRight),
    (Gesture::Swipe, Sides::BothAsOne),
];
const QUIET_TIME_OF_THE_FREELACE_PRO: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Noise {
    pub anc_levels: &'static [Choice<u8>],
    pub awareness_levels: &'static [Choice<u8>],
}

const MODES_ONLY: Noise = Noise {
    anc_levels: &[],
    awareness_levels: &[],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Features {
    pub noun: &'static str,
    pub noise: Option<Noise>,
    pub presets: Option<&'static [Choice<u8>]>,
    pub gestures: &'static [(Gesture, Sides)],
    pub switches: &'static [Switch],
    pub quiet_time: Option<Duration>,
    pub single_battery: bool,
}

const BATTERY_AND_ABOUT: Features = Features {
    noun: "earbuds",
    noise: None,
    presets: None,
    gestures: &[],
    switches: &[],
    quiet_time: None,
    single_battery: false,
};
const NOISE_MODES: Features = Features {
    noise: Some(MODES_ONLY),
    ..BATTERY_AND_ABOUT
};
const FREEBUDS_5I: Features = Features {
    noun: "earbuds",
    noise: Some(Noise {
        anc_levels: FOUR_LEVELS,
        awareness_levels: &[],
    }),
    presets: Some(PRESETS),
    gestures: EVERY_GESTURE,
    switches: EVERY_SWITCH,
    quiet_time: None,
    single_battery: false,
};

const MODELS: &[(&str, Features)] = &[
    ("huawei-freebuds-5i", FREEBUDS_5I),
    ("huawei-freebuds-6i", FREEBUDS_5I),
    (
        "huawei-freebuds-7i",
        Features {
            noise: Some(Noise {
                anc_levels: FOUR_LEVELS,
                awareness_levels: VOICE_BOOST,
            }),
            ..FREEBUDS_5I
        },
    ),
    (
        "huawei-freebuds-se-4-anc",
        Features {
            noise: Some(Noise {
                anc_levels: FOUR_LEVELS,
                awareness_levels: VOICE_BOOST,
            }),
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::TripleTap, Sides::LeftAndRight),
                (Gesture::LongTap, Sides::LeftAndRight),
                (Gesture::NoiseCycle, Sides::LeftAndRight),
            ],
            switches: &[Switch::LowLatency],
            ..FREEBUDS_5I
        },
    ),
    (
        "huawei-freebuds-pro-5",
        Features {
            noise: Some(Noise {
                anc_levels: FOUR_LEVELS,
                awareness_levels: VOICE_BOOST,
            }),
            presets: None,
            gestures: &[
                (Gesture::LongTap, Sides::LeftAndRight),
                (Gesture::NoiseCycle, Sides::LeftAndRight),
                (Gesture::Swipe, Sides::BothAsOne),
            ],
            ..FREEBUDS_5I
        },
    ),
    (
        "huawei-freebuds-pro-4",
        Features {
            noise: Some(Noise {
                anc_levels: THREE_LEVELS,
                awareness_levels: &[],
            }),
            presets: Some(PRESETS_AGREED_ON_NEWER_MODELS),
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::LongTap, Sides::LeftAndRight),
                (Gesture::NoiseCycle, Sides::LeftAndRight),
                (Gesture::Swipe, Sides::BothAsOne),
            ],
            switches: &[Switch::LowLatency],
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freeclip",
        Features {
            presets: Some(PRESETS_AGREED_ON_NEWER_MODELS),
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::Swipe, Sides::BothAsOne),
            ],
            switches: EVERY_SWITCH,
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freeclip-2",
        Features {
            presets: Some(PRESETS),
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::TripleTap, Sides::LeftAndRight),
                (Gesture::LongTap, Sides::LeftOnly),
                (Gesture::Swipe, Sides::BothAsOne),
            ],
            switches: EVERY_SWITCH,
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freebuds-4i",
        Features {
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::LongTap, Sides::LeftOnly),
                (Gesture::NoiseCycle, Sides::LeftOnly),
            ],
            switches: &[Switch::AutoPause],
            ..NOISE_MODES
        },
    ),
    (
        "huawei-freebuds-se-2",
        Features {
            presets: Some(PRESETS),
            gestures: &[
                (Gesture::DoubleTap, Sides::LeftAndRight),
                (Gesture::TripleTap, Sides::LeftAndRight),
            ],
            switches: &[Switch::LowLatency],
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freebuds-se",
        Features {
            gestures: &[(Gesture::DoubleTap, Sides::LeftAndRight)],
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freelace-pro-2",
        Features {
            noun: "neckband",
            single_battery: true,
            noise: Some(Noise {
                anc_levels: FOUR_LEVELS,
                awareness_levels: VOICE_BOOST,
            }),
            gestures: &[
                (Gesture::LongTap, Sides::LeftOnly),
                (Gesture::NoiseCycle, Sides::LeftOnly),
            ],
            switches: &[Switch::LowLatency, Switch::SoundQuality],
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "honor-earbuds-s2",
        Features {
            noise: Some(Noise {
                anc_levels: THREE_LEVELS,
                awareness_levels: &[],
            }),
            ..BATTERY_AND_ABOUT
        },
    ),
    ("huawei-freebuds-pro", NOISE_MODES),
    ("honor-earbuds-2-lite", NOISE_MODES),
    (
        "huawei-freebuds-7",
        Features {
            switches: &[Switch::SoundQuality],
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freebuds-studio",
        Features {
            noun: "headphones",
            single_battery: true,
            ..BATTERY_AND_ABOUT
        },
    ),
    (
        "huawei-freelace-pro",
        Features {
            noun: "neckband",
            quiet_time: Some(QUIET_TIME_OF_THE_FREELACE_PRO),
            ..BATTERY_AND_ABOUT
        },
    ),
];

impl Features {
    #[must_use]
    pub(super) fn of_product(product: &str) -> Features {
        let listed = MODELS.iter().find(|(id, _)| *id == product);
        listed.map_or(BATTERY_AND_ABOUT, |&(_, features)| features)
    }

    #[must_use]
    pub(super) fn sides_of(&self, gesture: Gesture) -> Option<Sides> {
        let mut gestures = self.gestures.iter();
        let (_, sides) = gestures.find(|(listed, _)| *listed == gesture)?;
        Some(*sides)
    }

    #[must_use]
    pub(super) fn reads(&self) -> Vec<Read> {
        let mut reads = vec![Read::Battery, Read::About];
        reads.extend(self.noise.map(|_| Read::Noise));
        reads.extend(self.switches.iter().map(|switch| switch.read()));
        reads.extend(self.presets.map(|_| Read::Equalizer));
        let gestures = self.gestures.iter();
        reads.extend(gestures.map(|(gesture, _)| Read::Gesture(*gesture)));
        reads
    }
}

#[cfg(test)]
mod tests;
