use super::*;
use crate::status_layout::Field;

const BUDS2: u16 = 0x0139;
const BUDS2_PRO: u16 = 0x0145;
const BUDS_FE: u16 = 0x014a;
const BUDS3_PRO: u16 = 0x0154;
const BUDS4: u16 = 0x0163;
const BUDS4_PRO: u16 = 0x0167;
const STATUS_BYTES: usize = 62;
const LATE_REVISION: u8 = 13;
const VOICE_DETECT: Switch = Switch::Flag(Flag::VoiceDetect);
const NOISE_WITH_ONE_EARBUD: Switch = Switch::Flag(Flag::NoiseWithOneEarbud);
const GESTURE_SWITCHES: [Switch; 3] = [
    Switch::MediaControls,
    Switch::AnswerCalls,
    Switch::DeclineCalls,
];
const THREE_MODES: [NoiseMode; 3] = [NoiseMode::Off, NoiseMode::Anc, NoiseMode::Ambient];
const FOUR_MODES: [NoiseMode; 4] = [
    NoiseMode::Off,
    NoiseMode::Anc,
    NoiseMode::Ambient,
    NoiseMode::Adaptive,
];

fn features_of(id: u16) -> Features {
    let features = Model::known(Some(id), "").features();
    features.expect("a supported model")
}

fn hold_of(id: u16) -> TouchHold {
    let hold = features_of(id).touch_hold;
    hold.expect("a model with touch and hold")
}

#[test]
fn every_colour_of_a_family_is_that_family_and_the_ids_beside_them_are_none() {
    let colours = [
        (Family::Buds2, 0x0139..=0x0141),
        (Family::Buds2Pro, 0x0145..=0x0148),
        (Family::BudsFe, 0x014a..=0x014b),
        (Family::Buds3Pro, 0x0154..=0x0155),
        (Family::Buds4, 0x0163..=0x0164),
        (Family::Buds4Pro, 0x0167..=0x0169),
    ];
    assert_eq!(colours.len(), Family::ALL.len());
    for (family, ids) in colours {
        for id in ids.clone() {
            assert_eq!(Model::known(Some(id), "").family, Some(family), "{id:#06x}");
        }
        for beside in [ids.start() - 1, ids.end() + 1] {
            assert_eq!(Model::known(Some(beside), "").family, None, "{beside:#06x}");
        }
    }
}

#[test]
fn an_id_no_family_has_leaves_the_family_to_the_product() {
    let of_no_family = [
        0x0101, 0x0102, 0x0116, 0x012a, 0x0142, 0x014d, 0x015b, 0x016b, 0x3801, 0x0000,
    ];
    let products = [
        (BUDS2_PRO_PRODUCT, Family::Buds2Pro),
        (BUDS3_PRO_PRODUCT, Family::Buds3Pro),
        (BUDS4_PRO_PRODUCT, Family::Buds4Pro),
    ];
    for id in of_no_family {
        for (product, family) in products {
            let a_colour_not_listed = Model::known(Some(id), product);
            assert_eq!(a_colour_not_listed.family, Some(family), "{id:#06x}");
        }
        for left_out in ["samsung-galaxy-buds-pro", "samsung-galaxy-buds3", ""] {
            let model = Model::known(Some(id), left_out);
            assert_eq!(model.family, None, "{id:#06x} {left_out}");
            assert_eq!(model.features(), None);
        }
    }
}

#[test]
fn an_id_a_family_has_decides_whatever_the_product() {
    let by_id = Model::known(Some(0x0155), BUDS4_PRO_PRODUCT);
    assert_eq!(by_id.family, Some(Family::Buds3Pro));
    let by_id = Model::known(Some(BUDS2), "samsung-galaxy-buds-pro");
    assert_eq!(by_id.family, Some(Family::Buds2));
}

#[test]
fn the_product_decides_the_model_when_there_is_no_id() {
    let products = [
        ("samsung-galaxy-buds2", Family::Buds2),
        ("samsung-galaxy-buds2-pro", Family::Buds2Pro),
        ("samsung-galaxy-buds-fe", Family::BudsFe),
        ("samsung-galaxy-buds3-pro", Family::Buds3Pro),
        ("samsung-galaxy-buds4", Family::Buds4),
        ("samsung-galaxy-buds4-pro", Family::Buds4Pro),
    ];
    assert_eq!(products.len(), Family::ALL.len());
    for (product, family) in products {
        let by_product = Model::known(None, product);
        assert_eq!(by_product.family, Some(family), "{product}");
    }
    for left_out in [
        "samsung-galaxy-buds",
        "samsung-galaxy-buds-plus",
        "samsung-galaxy-buds-live",
        "samsung-galaxy-buds-pro",
        "samsung-galaxy-buds-core",
        "samsung-galaxy-buds3",
        "samsung-galaxy-buds3-fe",
        "",
    ] {
        let unknown = Model::known(None, left_out);
        assert_eq!(unknown.family, None, "{left_out}");
        assert_eq!(unknown.features(), None);
    }
}

#[test]
fn the_id_is_the_end_of_the_model_service_among_the_uuids() {
    let uuids = [
        "0000110b-0000-1000-8000-00805f9b34fb".to_string(),
        "2e73a4ad-332d-41fc-90e2-16bef06523f2".to_string(),
        "d908aab5-7a90-4cbe-8641-86a553db0167".to_string(),
    ];
    assert_eq!(id_in_uuids(&uuids), Some(0x0167));
    assert_eq!(id_in_uuids(&uuids[..2]), None);
    assert_eq!(
        id_in_uuids(&["d908aab5-7a90-4cbe-8641-86a553dbzzzz".to_string()]),
        None
    );
}

#[test]
fn buds2_have_three_noise_modes_an_ambient_level_to_2_and_one_switch() {
    let features = features_of(BUDS2);
    assert_eq!(features.noise_modes, THREE_MODES);
    assert_eq!(features.ambient_level_max, Some(2));
    assert_eq!(features.anc_level_max, None);
    assert_eq!(features.balance_max, Some(32));
    assert_eq!(features.eq_presets, EqPreset::ALL);
    assert_eq!(features.switches, [NOISE_WITH_ONE_EARBUD]);
    assert!(!features.noise_cycle && !features.charging && !features.about);
}

#[test]
fn buds2_pro_have_three_noise_modes_no_level_and_voice_detect() {
    let features = features_of(BUDS2_PRO);
    assert_eq!(features.noise_modes, THREE_MODES);
    assert_eq!(features.ambient_level_max, None);
    assert_eq!(features.anc_level_max, None);
    assert_eq!(features.balance_max, Some(32));
    assert_eq!(features.eq_presets, EqPreset::ALL);
    assert_eq!(features.switches, [VOICE_DETECT, NOISE_WITH_ONE_EARBUD]);
    assert!(!features.noise_cycle && !features.charging && !features.about);
}

#[test]
fn buds_fe_have_three_noise_modes_and_nothing_else() {
    let features = features_of(BUDS_FE);
    assert_eq!(features.noise_modes, THREE_MODES);
    assert_eq!(features.ambient_level_max, None);
    assert_eq!(features.anc_level_max, None);
    assert_eq!(features.balance_max, None);
    assert!(features.eq_presets.is_empty());
    assert_eq!(features.touch_hold, None);
    assert!(features.switches.is_empty());
    assert!(!features.noise_cycle && !features.charging && !features.about);
}

#[test]
fn buds3_pro_have_four_noise_modes_an_anc_level_to_4_and_no_ambient_level_or_cycle() {
    for id in [0x0154, 0x0155] {
        let features = features_of(id);
        assert_eq!(features.noise_modes, FOUR_MODES);
        assert_eq!(features.ambient_level_max, None);
        assert_eq!(features.anc_level_max, Some(4));
        assert_eq!(features.balance_max, Some(32));
        assert_eq!(features.eq_presets, EqPreset::ALL);
        assert_eq!(features.switches, [VOICE_DETECT, NOISE_WITH_ONE_EARBUD]);
        assert!(features.charging);
        assert!(!features.noise_cycle && !features.about);
    }
}

#[test]
fn buds4_have_four_noise_modes_a_cycle_no_level_and_no_voice_siren_or_pause_switch() {
    for id in [0x0163, 0x0164] {
        let features = features_of(id);
        assert_eq!(features.noise_modes, FOUR_MODES);
        assert_eq!(features.ambient_level_max, None);
        assert_eq!(features.anc_level_max, None);
        assert_eq!(features.balance_max, Some(32));
        assert_eq!(features.eq_presets, EqPreset::ALL);
        assert_eq!(
            features.switches,
            [
                NOISE_WITH_ONE_EARBUD,
                Switch::Flag(Flag::AdjustSoundToFit),
                Switch::Flag(Flag::InEarCalls),
                Switch::MediaControls,
                Switch::AnswerCalls,
                Switch::DeclineCalls,
            ]
        );
        assert!(features.noise_cycle && features.charging && features.about);
    }
}

#[test]
fn every_buds4_pro_colour_has_all_four_noise_modes_both_levels_and_every_switch() {
    for id in [0x0167, 0x0168, 0x0169] {
        let features = features_of(id);
        assert_eq!(features.noise_modes, FOUR_MODES);
        assert_eq!(features.ambient_level_max, Some(4));
        assert_eq!(features.anc_level_max, Some(4));
        assert_eq!(features.balance_max, Some(32));
        assert_eq!(features.eq_presets, EqPreset::ALL);
        assert_eq!(features.switches, Switch::ALL);
        assert!(features.noise_cycle && features.charging && features.about);
    }
}

#[test]
fn a_family_has_a_level_or_switch_exactly_when_its_status_carries_the_byte() {
    let mut status = [1; STATUS_BYTES];
    status[0] = LATE_REVISION;
    for &family in Family::ALL {
        let features = family.features();
        let carried = |field: Field| features.status.byte(&status, field).is_some();
        let levels = [
            (Field::AmbientLevel, features.ambient_level_max),
            (Field::AncLevel, features.anc_level_max),
            (Field::Balance, features.balance_max),
        ];
        for (field, max) in levels {
            assert_eq!(carried(field), max.is_some(), "{family:?} {field:?}");
        }
        for &flag in Flag::ALL {
            let offered = features.switches.contains(&Switch::Flag(flag));
            assert_eq!(carried(Field::Flag(flag)), offered, "{family:?} {flag:?}");
        }
        for gesture in GESTURE_SWITCHES {
            let offered = features.switches.contains(&gesture);
            assert_eq!(carried(Field::Gestures), offered, "{family:?} {gesture:?}");
        }
        assert_eq!(
            carried(Field::NoiseCycle),
            features.noise_cycle,
            "{family:?}"
        );
    }
}

#[test]
fn only_the_buds4_families_set_the_pinch_gestures_and_ask_about_the_earbuds() {
    for &family in Family::ALL {
        let features = family.features();
        let is_buds4 = matches!(family, Family::Buds4 | Family::Buds4Pro);
        for gesture in GESTURE_SWITCHES {
            let offered = features.switches.contains(&gesture);
            assert_eq!(offered, is_buds4, "{family:?} {gesture:?}");
        }
        assert_eq!(features.about, is_buds4, "{family:?}");
        assert_eq!(features.noise_cycle, is_buds4, "{family:?}");
    }
}

#[test]
fn buds2_and_buds2_pro_hold_for_volume_and_spotify_too_and_the_newer_models_do_not() {
    for id in [BUDS2, BUDS2_PRO] {
        let hold = hold_of(id);
        assert_eq!(
            hold.actions(),
            [
                HoldAction::VoiceAssistant,
                HoldAction::Noise,
                HoldAction::Volume,
                HoldAction::Spotify,
            ]
        );
        assert_eq!(hold.action_of(3), Some(HoldAction::Volume));
        assert_eq!(hold.action_of(4), Some(HoldAction::Spotify));
        for code_of_another_model in [0, 5, 6] {
            assert_eq!(hold.action_of(code_of_another_model), None);
        }
    }
    for id in [BUDS3_PRO, BUDS4, BUDS4_PRO] {
        let hold = hold_of(id);
        assert_eq!(
            hold.actions(),
            [HoldAction::VoiceAssistant, HoldAction::Noise]
        );
        assert_eq!(hold.action_of(1), Some(HoldAction::VoiceAssistant));
        assert_eq!(hold.action_of(2), Some(HoldAction::Noise));
        for code_of_another_model in [0, 3, 4, 5, 6] {
            assert_eq!(hold.action_of(code_of_another_model), None);
        }
        let held = Sides { left: 2, right: 2 };
        assert_eq!(hold.with_action(held, Side::Left, HoldAction::Volume), None);
        assert_eq!(
            hold.with_action(held, Side::Left, HoldAction::Spotify),
            None
        );
    }
}

#[test]
fn only_the_buds4_families_name_an_assistant_for_each_side() {
    for id in [BUDS2, BUDS2_PRO, BUDS3_PRO] {
        assert_eq!(hold_of(id).assistants(), None);
    }
    for id in [BUDS4, BUDS4_PRO] {
        assert_eq!(hold_of(id).assistants(), Some(Sides { left: 0, right: 0 }));
    }
}

#[test]
fn a_side_takes_its_action_and_the_other_side_keeps_its_code() {
    let hold = hold_of(BUDS4_PRO);
    let held = Sides { left: 2, right: 5 };
    assert_eq!(
        hold.with_action(held, Side::Left, HoldAction::VoiceAssistant),
        Some(Sides { left: 1, right: 5 })
    );
    assert_eq!(
        hold.with_action(held, Side::Right, HoldAction::Noise),
        Some(Sides { left: 2, right: 2 })
    );
}

#[test]
fn on_a_model_with_volume_it_is_held_on_both_sides_or_neither() {
    let hold = hold_of(BUDS2_PRO);
    let held = Sides { left: 1, right: 4 };
    let both = hold.with_action(held, Side::Left, HoldAction::Volume);
    assert_eq!(both, Some(Sides { left: 3, right: 3 }));
    let neither = hold.with_action(
        Sides { left: 3, right: 3 },
        Side::Right,
        HoldAction::Spotify,
    );
    assert_eq!(neither, Some(Sides { left: 2, right: 4 }));
}
