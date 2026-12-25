use std::ops::RangeInclusive;

use super::choices::EqPreset;
use super::choices::HoldAction;
use super::choices::NoiseMode;
use super::settings::Side;
use super::settings::Sides;
use super::status_layout::StatusLayout;
use super::switch::Flag;
use super::switch::Switch;

const MODEL_SERVICE_BEFORE_ID: &str = "d908aab5-7a90-4cbe-8641-86a553db";
const HEX: u32 = 16;
const BUDS2_IDS: RangeInclusive<u16> = 0x0139..=0x0141;
const BUDS2_PRO_IDS: RangeInclusive<u16> = 0x0145..=0x0148;
const BUDS_FE_IDS: RangeInclusive<u16> = 0x014a..=0x014b;
const BUDS3_PRO_IDS: RangeInclusive<u16> = 0x0154..=0x0155;
const BUDS4_IDS: RangeInclusive<u16> = 0x0163..=0x0164;
const BUDS4_PRO_IDS: RangeInclusive<u16> = 0x0167..=0x0169;
const BUDS2_PRODUCT: &str = "samsung-galaxy-buds2";
const BUDS2_PRO_PRODUCT: &str = "samsung-galaxy-buds2-pro";
const BUDS_FE_PRODUCT: &str = "samsung-galaxy-buds-fe";
const BUDS3_PRO_PRODUCT: &str = "samsung-galaxy-buds3-pro";
const BUDS4_PRODUCT: &str = "samsung-galaxy-buds4";
const BUDS4_PRO_PRODUCT: &str = "samsung-galaxy-buds4-pro";
const BUDS2_AMBIENT_LEVEL_MAX: u8 = 2;
const BUDS3_PRO_ANC_LEVEL_MAX: u8 = 4;
const BUDS4_PRO_AMBIENT_LEVEL_MAX: u8 = 4;
const BUDS4_PRO_ANC_LEVEL_MAX: u8 = 4;
const BALANCE_MAX: u8 = 32;
const NO_ASSISTANT: u8 = 0;
const OFF_ANC_OR_AMBIENT: &[NoiseMode] = &[NoiseMode::Off, NoiseMode::Anc, NoiseMode::Ambient];
const NO_EQ_PRESET: &[EqPreset] = &[];
const NO_SWITCH: &[Switch] = &[];
const VOICE_ASSISTANT_OR_NOISE: &[HoldCode] = &[
    HoldCode {
        action: HoldAction::VoiceAssistant,
        wire: 1,
    },
    HoldCode {
        action: HoldAction::Noise,
        wire: 2,
    },
];
const WITH_VOLUME_AND_SPOTIFY: &[HoldCode] = &[
    HoldCode {
        action: HoldAction::VoiceAssistant,
        wire: 1,
    },
    HoldCode {
        action: HoldAction::Noise,
        wire: 2,
    },
    HoldCode {
        action: HoldAction::Volume,
        wire: 3,
    },
    HoldCode {
        action: HoldAction::Spotify,
        wire: 4,
    },
];
const BUDS2_SWITCHES: &[Switch] = &[Switch::Flag(Flag::NoiseWithOneEarbud)];
const WITH_VOICE_DETECT: &[Switch] = &[
    Switch::Flag(Flag::VoiceDetect),
    Switch::Flag(Flag::NoiseWithOneEarbud),
];
const BUDS4_SWITCHES: &[Switch] = &[
    Switch::Flag(Flag::NoiseWithOneEarbud),
    Switch::Flag(Flag::AdjustSoundToFit),
    Switch::Flag(Flag::InEarCalls),
    Switch::MediaControls,
    Switch::AnswerCalls,
    Switch::DeclineCalls,
];

const BUDS2_FEATURES: Features = Features {
    status: StatusLayout::BUDS2,
    charging: false,
    noise_modes: OFF_ANC_OR_AMBIENT,
    noise_cycle: false,
    ambient_level_max: Some(BUDS2_AMBIENT_LEVEL_MAX),
    anc_level_max: None,
    balance_max: Some(BALANCE_MAX),
    eq_presets: EqPreset::ALL,
    touch_hold: Some(TouchHold {
        codes: WITH_VOLUME_AND_SPOTIFY,
        names_assistants: false,
    }),
    switches: BUDS2_SWITCHES,
    about: false,
};
const BUDS2_PRO_FEATURES: Features = Features {
    status: StatusLayout::BUDS2_PRO,
    charging: false,
    noise_modes: OFF_ANC_OR_AMBIENT,
    noise_cycle: false,
    ambient_level_max: None,
    anc_level_max: None,
    balance_max: Some(BALANCE_MAX),
    eq_presets: EqPreset::ALL,
    touch_hold: Some(TouchHold {
        codes: WITH_VOLUME_AND_SPOTIFY,
        names_assistants: false,
    }),
    switches: WITH_VOICE_DETECT,
    about: false,
};
const BUDS_FE_FEATURES: Features = Features {
    status: StatusLayout::BUDS_FE,
    charging: false,
    noise_modes: OFF_ANC_OR_AMBIENT,
    noise_cycle: false,
    ambient_level_max: None,
    anc_level_max: None,
    balance_max: None,
    eq_presets: NO_EQ_PRESET,
    touch_hold: None,
    switches: NO_SWITCH,
    about: false,
};
const BUDS3_PRO_FEATURES: Features = Features {
    status: StatusLayout::BUDS3_PRO,
    charging: true,
    noise_modes: NoiseMode::ALL,
    noise_cycle: false,
    ambient_level_max: None,
    anc_level_max: Some(BUDS3_PRO_ANC_LEVEL_MAX),
    balance_max: Some(BALANCE_MAX),
    eq_presets: EqPreset::ALL,
    touch_hold: Some(TouchHold {
        codes: VOICE_ASSISTANT_OR_NOISE,
        names_assistants: false,
    }),
    switches: WITH_VOICE_DETECT,
    about: false,
};
const BUDS4_FEATURES: Features = Features {
    status: StatusLayout::BUDS4,
    charging: true,
    noise_modes: NoiseMode::ALL,
    noise_cycle: true,
    ambient_level_max: None,
    anc_level_max: None,
    balance_max: Some(BALANCE_MAX),
    eq_presets: EqPreset::ALL,
    touch_hold: Some(TouchHold {
        codes: VOICE_ASSISTANT_OR_NOISE,
        names_assistants: true,
    }),
    switches: BUDS4_SWITCHES,
    about: true,
};
const BUDS4_PRO_FEATURES: Features = Features {
    status: StatusLayout::BUDS4_PRO,
    charging: true,
    noise_modes: NoiseMode::ALL,
    noise_cycle: true,
    ambient_level_max: Some(BUDS4_PRO_AMBIENT_LEVEL_MAX),
    anc_level_max: Some(BUDS4_PRO_ANC_LEVEL_MAX),
    balance_max: Some(BALANCE_MAX),
    eq_presets: EqPreset::ALL,
    touch_hold: Some(TouchHold {
        codes: VOICE_ASSISTANT_OR_NOISE,
        names_assistants: true,
    }),
    switches: Switch::ALL,
    about: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Buds2,
    Buds2Pro,
    BudsFe,
    Buds3Pro,
    Buds4,
    Buds4Pro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HoldCode {
    pub action: HoldAction,
    pub wire: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TouchHold {
    pub codes: &'static [HoldCode],
    pub names_assistants: bool,
}

impl TouchHold {
    #[must_use]
    pub(super) fn actions(&self) -> Vec<HoldAction> {
        self.codes.iter().map(|code| code.action).collect()
    }

    #[must_use]
    pub(super) fn action_of(&self, wire: u8) -> Option<HoldAction> {
        let code = self.codes.iter().find(|code| code.wire == wire)?;
        Some(code.action)
    }

    fn wire_of(&self, action: HoldAction) -> Option<u8> {
        let code = self.codes.iter().find(|code| code.action == action)?;
        Some(code.wire)
    }

    #[must_use]
    pub(super) fn assistants(&self) -> Option<Sides> {
        self.names_assistants.then_some(Sides::both(NO_ASSISTANT))
    }

    #[must_use]
    pub(super) fn with_action(&self, held: Sides, side: Side, action: HoldAction) -> Option<Sides> {
        let chosen = self.wire_of(action)?;
        let volume = self.wire_of(HoldAction::Volume);
        let other_side = held.on(side.other());
        let beside = if Some(chosen) == volume {
            chosen
        } else if Some(other_side) == volume {
            self.wire_of(HoldAction::Noise).unwrap_or(chosen)
        } else {
            other_side
        };
        Some(Sides::both(beside).with(side, chosen))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Features {
    pub status: StatusLayout,
    pub charging: bool,
    pub noise_modes: &'static [NoiseMode],
    pub noise_cycle: bool,
    pub ambient_level_max: Option<u8>,
    pub anc_level_max: Option<u8>,
    pub balance_max: Option<u8>,
    pub eq_presets: &'static [EqPreset],
    pub touch_hold: Option<TouchHold>,
    pub switches: &'static [Switch],
    pub about: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Model {
    pub family: Option<Family>,
}

impl Family {
    pub(super) const ALL: &'static [Family] = &[
        Family::Buds2,
        Family::Buds2Pro,
        Family::BudsFe,
        Family::Buds3Pro,
        Family::Buds4,
        Family::Buds4Pro,
    ];

    fn ids(self) -> RangeInclusive<u16> {
        match self {
            Family::Buds2 => BUDS2_IDS,
            Family::Buds2Pro => BUDS2_PRO_IDS,
            Family::BudsFe => BUDS_FE_IDS,
            Family::Buds3Pro => BUDS3_PRO_IDS,
            Family::Buds4 => BUDS4_IDS,
            Family::Buds4Pro => BUDS4_PRO_IDS,
        }
    }

    fn product(self) -> &'static str {
        match self {
            Family::Buds2 => BUDS2_PRODUCT,
            Family::Buds2Pro => BUDS2_PRO_PRODUCT,
            Family::BudsFe => BUDS_FE_PRODUCT,
            Family::Buds3Pro => BUDS3_PRO_PRODUCT,
            Family::Buds4 => BUDS4_PRODUCT,
            Family::Buds4Pro => BUDS4_PRO_PRODUCT,
        }
    }

    fn of_id(id: u16) -> Option<Family> {
        let mut families = Family::ALL.iter().copied();
        families.find(|family| family.ids().contains(&id))
    }

    fn of_product(product: &str) -> Option<Family> {
        let mut families = Family::ALL.iter().copied();
        families.find(|family| family.product() == product)
    }

    fn features(self) -> Features {
        match self {
            Family::Buds2 => BUDS2_FEATURES,
            Family::Buds2Pro => BUDS2_PRO_FEATURES,
            Family::BudsFe => BUDS_FE_FEATURES,
            Family::Buds3Pro => BUDS3_PRO_FEATURES,
            Family::Buds4 => BUDS4_FEATURES,
            Family::Buds4Pro => BUDS4_PRO_FEATURES,
        }
    }
}

impl Model {
    #[must_use]
    pub(super) fn known(id: Option<u16>, product: &str) -> Model {
        let of_id = id.and_then(Family::of_id);
        Model {
            family: of_id.or_else(|| Family::of_product(product)),
        }
    }

    #[must_use]
    pub(super) fn features(self) -> Option<Features> {
        self.family.map(Family::features)
    }
}

#[must_use]
pub(super) fn id_in_uuids(uuids: &[String]) -> Option<u16> {
    uuids
        .iter()
        .filter_map(|uuid| uuid.strip_prefix(MODEL_SERVICE_BEFORE_ID))
        .find_map(|id| u16::from_str_radix(id, HEX).ok())
}

#[cfg(test)]
mod tests;
