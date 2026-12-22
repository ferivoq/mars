use super::message::Preset;
use super::noise::Strength;

const EVERY_STRENGTH: &[Strength] = &Strength::ALL;
const HIGH_AND_LOW: &[Strength] = &[Strength::High, Strength::Low];
const NO_STRENGTH_CHOICE: &[Strength] = &[];
const PRESETS_WITH_CUSTOM_AND_DIRAC: &[Preset] = &[
    Preset::Pop,
    Preset::Rock,
    Preset::Electronic,
    Preset::EnhanceVocals,
    Preset::Classical,
    Preset::Custom,
    Preset::Dirac,
];
const PRESETS_WITH_CUSTOM: &[Preset] = &[
    Preset::Pop,
    Preset::Rock,
    Preset::Electronic,
    Preset::EnhanceVocals,
    Preset::Classical,
    Preset::Custom,
];
const PRESETS_WITH_DIRAC: &[Preset] = &[
    Preset::Pop,
    Preset::Rock,
    Preset::Electronic,
    Preset::EnhanceVocals,
    Preset::Classical,
    Preset::Dirac,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RingForm {
    Whole,
    EachSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Features {
    pub noise: Option<&'static [Strength]>,
    pub low_latency: bool,
    pub in_ear: bool,
    pub presets: &'static [Preset],
    pub bass: bool,
    pub ring: Option<RingForm>,
}

const BATTERY_ALONE: Features = Features {
    noise: None,
    low_latency: false,
    in_ear: false,
    presets: &[],
    bass: false,
    ring: None,
};
const BATTERY_AND_LATENCY: Features = Features {
    low_latency: true,
    ..BATTERY_ALONE
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Model {
    Ear1,
    Ear2,
    Ear2024,
    EarA,
    Ear3,
    Headphone1,
    CmfBudsPro2,
    CmfBuds2,
    CmfBuds2Plus,
    CmfBuds2a,
    LatencyAtMost,
    Unknown,
}

impl Model {
    #[must_use]
    pub(super) fn of_product(product: &str) -> Model {
        match product {
            "nothing-ear-1" => Model::Ear1,
            "nothing-ear-2" => Model::Ear2,
            "nothing-ear" => Model::Ear2024,
            "nothing-ear-a" => Model::EarA,
            "nothing-feraligatr" => Model::Ear3,
            "nothing-headphone-1" => Model::Headphone1,
            "nothing-cmf-buds-pro-2" => Model::CmfBudsPro2,
            "nothing-cmf-buds-2" => Model::CmfBuds2,
            "nothing-cmf-buds-2-plus" => Model::CmfBuds2Plus,
            "nothing-cmf-buds-2a" => Model::CmfBuds2a,
            "nothing-ear-stick"
            | "nothing-ear-open"
            | "nothing-cmf-buds"
            | "nothing-cmf-buds-pro"
            | "nothing-cmf-neckband-pro"
            | "nothing-cmf-headphone-pro" => Model::LatencyAtMost,
            _ => Model::Unknown,
        }
    }

    #[must_use]
    pub(super) fn features(self) -> Features {
        match self {
            Model::Ear1 => Features {
                noise: Some(HIGH_AND_LOW),
                in_ear: true,
                ring: Some(RingForm::Whole),
                ..BATTERY_AND_LATENCY
            },
            Model::Ear2 => Features {
                noise: Some(HIGH_AND_LOW),
                in_ear: true,
                ..BATTERY_AND_LATENCY
            },
            Model::Ear2024 | Model::Ear3 | Model::Headphone1 => Features {
                noise: Some(EVERY_STRENGTH),
                ..BATTERY_AND_LATENCY
            },
            Model::EarA => Features {
                noise: Some(EVERY_STRENGTH),
                in_ear: true,
                ..BATTERY_AND_LATENCY
            },
            Model::CmfBudsPro2 => Features {
                noise: Some(EVERY_STRENGTH),
                in_ear: true,
                presets: PRESETS_WITH_CUSTOM_AND_DIRAC,
                ring: Some(RingForm::EachSide),
                ..BATTERY_AND_LATENCY
            },
            Model::CmfBuds2 => Features {
                noise: Some(EVERY_STRENGTH),
                in_ear: true,
                presets: PRESETS_WITH_CUSTOM_AND_DIRAC,
                ..BATTERY_AND_LATENCY
            },
            Model::CmfBuds2Plus => Features {
                noise: Some(EVERY_STRENGTH),
                in_ear: true,
                presets: PRESETS_WITH_CUSTOM,
                bass: true,
                ring: Some(RingForm::EachSide),
                ..BATTERY_AND_LATENCY
            },
            Model::CmfBuds2a => Features {
                noise: Some(NO_STRENGTH_CHOICE),
                presets: PRESETS_WITH_DIRAC,
                bass: true,
                ..BATTERY_AND_LATENCY
            },
            Model::LatencyAtMost => BATTERY_AND_LATENCY,
            Model::Unknown => BATTERY_ALONE,
        }
    }
}

#[cfg(test)]
mod tests;
