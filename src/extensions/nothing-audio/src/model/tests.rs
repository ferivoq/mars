use super::*;

const WITH_CONTROLS: [(&str, Model); 10] = [
    ("nothing-ear-1", Model::Ear1),
    ("nothing-ear-2", Model::Ear2),
    ("nothing-ear", Model::Ear2024),
    ("nothing-ear-a", Model::EarA),
    ("nothing-feraligatr", Model::Ear3),
    ("nothing-headphone-1", Model::Headphone1),
    ("nothing-cmf-buds-pro-2", Model::CmfBudsPro2),
    ("nothing-cmf-buds-2", Model::CmfBuds2),
    ("nothing-cmf-buds-2-plus", Model::CmfBuds2Plus),
    ("nothing-cmf-buds-2a", Model::CmfBuds2a),
];
const LATENCY_AT_MOST: [&str; 6] = [
    "nothing-ear-stick",
    "nothing-ear-open",
    "nothing-cmf-buds",
    "nothing-cmf-buds-pro",
    "nothing-cmf-neckband-pro",
    "nothing-cmf-headphone-pro",
];
const UNKNOWN: [&str; 6] = [
    "",
    "nothing-espeon",
    "nothing-corsola",
    "nothing-particles",
    "nothing-neckband-pro",
    "nothing-ear-3a",
];

#[test]
fn a_product_id_names_its_model() {
    for (product, model) in WITH_CONTROLS {
        assert_eq!(Model::of_product(product), model, "{product}");
    }
}

#[test]
fn a_model_without_a_built_control_gets_the_battery_and_the_latency_question() {
    for product in LATENCY_AT_MOST {
        let has = Model::of_product(product).features();
        assert_eq!(has, BATTERY_AND_LATENCY, "{product}");
    }
}

#[test]
fn a_product_not_in_the_table_gets_the_battery_alone() {
    for product in UNKNOWN {
        assert_eq!(Model::of_product(product), Model::Unknown, "{product}");
    }
    assert_eq!(Model::Unknown.features(), BATTERY_ALONE);
}

#[test]
fn each_model_offers_its_own_strengths() {
    for model in [Model::Ear1, Model::Ear2] {
        assert_eq!(model.features().noise, Some(HIGH_AND_LOW), "{model:?}");
    }
    let every = [
        Model::Ear2024,
        Model::EarA,
        Model::Ear3,
        Model::Headphone1,
        Model::CmfBudsPro2,
        Model::CmfBuds2,
        Model::CmfBuds2Plus,
    ];
    for model in every {
        assert_eq!(model.features().noise, Some(EVERY_STRENGTH), "{model:?}");
    }
    assert_eq!(Model::CmfBuds2a.features().noise, Some(NO_STRENGTH_CHOICE));
}

#[test]
fn in_ear_detection_is_on_the_models_two_sources_name() {
    let with = [
        Model::Ear1,
        Model::Ear2,
        Model::EarA,
        Model::CmfBudsPro2,
        Model::CmfBuds2,
        Model::CmfBuds2Plus,
    ];
    for (_, model) in WITH_CONTROLS {
        assert_eq!(model.features().in_ear, with.contains(&model), "{model:?}");
    }
}

#[test]
fn presets_bass_and_ring_are_on_the_models_two_sources_name() {
    for (_, model) in WITH_CONTROLS {
        let has = model.features();
        let presets: &[Preset] = match model {
            Model::CmfBudsPro2 | Model::CmfBuds2 => PRESETS_WITH_CUSTOM_AND_DIRAC,
            Model::CmfBuds2Plus => PRESETS_WITH_CUSTOM,
            Model::CmfBuds2a => PRESETS_WITH_DIRAC,
            _ => &[],
        };
        assert_eq!(has.presets, presets, "{model:?}");
        let bass = [Model::CmfBuds2Plus, Model::CmfBuds2a].contains(&model);
        assert_eq!(has.bass, bass, "{model:?}");
        let ring = match model {
            Model::Ear1 => Some(RingForm::Whole),
            Model::CmfBudsPro2 | Model::CmfBuds2Plus => Some(RingForm::EachSide),
            _ => None,
        };
        assert_eq!(has.ring, ring, "{model:?}");
    }
}

#[test]
fn dirac_is_offered_on_the_three_models_gadgetbridge_lists_it_for_and_no_other() {
    let with = [Model::CmfBudsPro2, Model::CmfBuds2, Model::CmfBuds2a];
    for (_, model) in WITH_CONTROLS {
        let offered = model.features().presets.contains(&Preset::Dirac);
        assert_eq!(offered, with.contains(&model), "{model:?}");
    }
    assert!(!PRESETS_WITH_DIRAC.contains(&Preset::Custom));
}
