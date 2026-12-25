use mars_ext_accessory::SERIAL_PORT_SERVICE;

use super::battery::Cells;
use super::modes::ModeLayout;
use super::state_layout::StateLayout;
use super::switch::Flag;
use super::switch::ModeSwitch;
use super::switch::Switch;

const LIBERTY_4_NC_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3947";
const LIBERTY_3_PRO_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3952";
const LIFE_P3_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3939";
const LIFE_NOTE_3_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3933";
const P20I_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3949";
const P40I_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3955";
const SPACE_A40_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3936";
const SPACE_ONE_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3035";
const SPACE_Q45_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3040";
const LIFE_Q30_PRODUCT: &str = "anker-soundcore-life-q30";
const Q20I_PRODUCT: &str = "anker-soundcore-soundcore-q20i";
const LIBERTY_AIR_2_PRO_PRODUCT: &str = "anker-soundcore-liberty-air-2-pro";
const LIBERTY_4_NC_STRENGTHS: u8 = 5;
const LIBERTY_3_PRO_STRENGTHS: u8 = 3;
const NO_SWITCH: &[Switch] = &[];
const LIBERTY_SWITCHES: &[Switch] = &[
    Switch::Mode(ModeSwitch::AdaptiveAnc),
    Switch::Mode(ModeSwitch::WindNoise),
    Switch::Mode(ModeSwitch::VocalMode),
    Switch::Flag(Flag::TouchTone),
    Switch::Flag(Flag::WearDetection),
    Switch::Flag(Flag::WearingTone),
];

pub(super) const SERVICES: &[&str] = &[
    LIBERTY_4_NC_SERVICE,
    LIBERTY_3_PRO_SERVICE,
    LIFE_P3_SERVICE,
    LIFE_NOTE_3_SERVICE,
    P20I_SERVICE,
    P40I_SERVICE,
    SPACE_A40_SERVICE,
    SPACE_ONE_SERVICE,
    SPACE_Q45_SERVICE,
    SERIAL_PORT_SERVICE,
];

const OWN_SERVICE_MODELS: &[(&str, Features)] = &[
    (LIBERTY_4_NC_SERVICE, LIBERTY_4_NC),
    (LIBERTY_3_PRO_SERVICE, LIBERTY_3_PRO),
    (LIFE_P3_SERVICE, LIFE_P3),
    (LIFE_NOTE_3_SERVICE, LIFE_P3),
    (P20I_SERVICE, P20I),
    (P40I_SERVICE, P40I),
    (SPACE_A40_SERVICE, SPACE_A40),
    (SPACE_ONE_SERVICE, SPACE_ONE),
    (SPACE_Q45_SERVICE, SPACE_Q45),
];

const SERIAL_PORT_MODELS: &[(&str, Features)] = &[
    (LIFE_Q30_PRODUCT, LIFE_Q30),
    (Q20I_PRODUCT, Q20I),
    (LIBERTY_AIR_2_PRO_PRODUCT, LIBERTY_AIR_2_PRO),
];

const LIFE_Q30: Features = Features {
    cells: Cells::Single,
    state: Some(StateLayout::LifeQ30),
    modes: Some(ModeLayout::LifeQ30),
    manual_strengths: 0,
    equalizer: true,
    switches: NO_SWITCH,
};
const LIFE_P3: Features = battery_alone(Cells::Pair { case: true }, StateLayout::LifeP3);
const P20I: Features = battery_alone(Cells::Pair { case: false }, StateLayout::P20i);
const P40I: Features = battery_alone(Cells::Pair { case: true }, StateLayout::P40i);
const SPACE_A40: Features = battery_alone(Cells::Pair { case: false }, StateLayout::SpaceA40);
const SPACE_ONE: Features = battery_alone(Cells::Single, StateLayout::SpaceOne);
const SPACE_Q45: Features = battery_alone(Cells::Single, StateLayout::SpaceQ45);
const Q20I: Features = battery_alone(Cells::Single, StateLayout::Q20i);
const LIBERTY_AIR_2_PRO: Features =
    battery_alone(Cells::Pair { case: false }, StateLayout::LibertyAir2Pro);
const LIBERTY_3_PRO: Features = Features {
    cells: Cells::Pair { case: true },
    state: Some(StateLayout::Liberty3Pro),
    modes: Some(ModeLayout::Liberty3Pro),
    manual_strengths: LIBERTY_3_PRO_STRENGTHS,
    equalizer: false,
    switches: LIBERTY_SWITCHES,
};
const LIBERTY_4_NC: Features = Features {
    cells: Cells::Pair { case: true },
    state: Some(StateLayout::Liberty4Nc),
    modes: Some(ModeLayout::Liberty4Nc),
    manual_strengths: LIBERTY_4_NC_STRENGTHS,
    equalizer: false,
    switches: LIBERTY_SWITCHES,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Features {
    pub cells: Cells,
    pub state: Option<StateLayout>,
    pub modes: Option<ModeLayout>,
    pub manual_strengths: u8,
    pub equalizer: bool,
    pub switches: &'static [Switch],
}

const fn battery_alone(cells: Cells, state: StateLayout) -> Features {
    Features {
        cells,
        state: Some(state),
        modes: None,
        manual_strengths: 0,
        equalizer: false,
        switches: NO_SWITCH,
    }
}

impl Features {
    #[must_use]
    pub(super) fn known(uuids: &[String], product: &str) -> Option<Features> {
        let lists = |service: &str| uuids.iter().any(|uuid| uuid.eq_ignore_ascii_case(service));
        let mut own = OWN_SERVICE_MODELS.iter();
        if let Some((_, features)) = own.find(|(service, _)| lists(service)) {
            return Some(*features);
        }
        if !lists(SERIAL_PORT_SERVICE) {
            return None;
        }
        let mut by_product = SERIAL_PORT_MODELS.iter();
        let model = by_product.find(|(named, _)| *named == product);
        model.map(|(_, features)| *features)
    }
}

#[cfg(test)]
mod tests;
