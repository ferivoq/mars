use super::*;

const WRITTEN_SOMEWHERE: [Model; 8] = [
    Model::Qc35,
    Model::Nc700,
    Model::Qc45,
    Model::QcHeadphones,
    Model::Ultra2Headphones,
    Model::Ultra2Earbuds,
    Model::QcEarbuds,
    Model::UltraOpen,
];

fn accesses(has: &Features) -> [Access; 9] {
    [
        has.modes,
        has.cnc,
        has.anr,
        has.eq,
        has.multipoint,
        has.self_voice,
        has.auto_off,
        has.shortcut,
        has.prompts,
    ]
}

#[test]
fn the_product_id_a_device_reports_names_its_model() {
    let models = [
        (0x400c, Model::Qc35),
        (0x4020, Model::Qc35),
        (0x4024, Model::Nc700),
        (0x4039, Model::Qc45),
        (0x4075, Model::QcHeadphones),
        (0x4082, Model::Ultra2Headphones),
        (0x4062, Model::Ultra2Earbuds),
        (0x402f, Model::QcEarbuds),
        (0x4068, Model::UltraOpen),
        (0x4066, Model::Unreported(Kind::Headphones)),
        (0x4072, Model::Unreported(Kind::Earbuds)),
    ];
    for (id, model) in models {
        assert_eq!(Model::of_product_id(id), Some(model), "{id:#06x}");
    }
    assert_eq!(Model::of_product_id(0xbc59), None);
}

#[test]
fn the_catalogue_id_names_the_model_until_the_device_reports_its_own() {
    let models = [
        ("bose-quietcomfort-35-ii", Model::Qc35),
        ("bose-noise-cancelling-headphones-700", Model::Nc700),
        ("bose-quietcomfort-45", Model::Qc45),
        ("bose-quietcomfort-headphones", Model::QcHeadphones),
        (
            "bose-quietcomfort-ultra-earbuds-2nd-gen",
            Model::Ultra2Earbuds,
        ),
        ("bose-quietcomfort-earbuds-2020", Model::QcEarbuds),
        ("bose-ultra-open-earbuds", Model::UltraOpen),
        (
            "bose-quietcomfort-ultra-headphones",
            Model::Unreported(Kind::Headphones),
        ),
        (
            "bose-quietcomfort-earbuds-2024",
            Model::Unreported(Kind::Earbuds),
        ),
        ("bose-soundlink-flex", Model::Speaker),
        ("", Model::Unknown),
    ];
    for (product, model) in models {
        assert_eq!(Model::of_product(product), model, "{product}");
    }
}

#[test]
fn a_speaker_has_no_features_and_an_unknown_model_only_battery_and_firmware() {
    assert_eq!(Model::Speaker.features(), None);
    assert_eq!(Model::Speaker.noun(), "speaker");
    let unknown = Model::Unknown.features().expect("the common features");
    assert_eq!(unknown.questions(), [Question::Battery, Question::Firmware]);
    assert_eq!(accesses(&unknown), [Access::No; 9]);
}

#[test]
fn a_model_with_no_hardware_report_is_read_and_never_written() {
    for kind in [Kind::Headphones, Kind::Earbuds] {
        let model = Model::Unreported(kind);
        let has = model.features().expect("features");
        assert!(!accesses(&has).contains(&Access::Write), "{kind:?}");
        assert!(accesses(&has).contains(&Access::Read), "{kind:?}");
        assert!(!has.questions().contains(&Question::Modes), "{kind:?}");
        assert_eq!(model.noun(), kind.noun());
    }
}

#[test]
fn every_tested_model_has_something_to_write_and_only_the_700_needs_notifications() {
    for model in WRITTEN_SOMEWHERE {
        let has = model.features().expect("features");
        assert!(accesses(&has).contains(&Access::Write), "{model:?}");
        assert_eq!(has.notifications, model == Model::Nc700, "{model:?}");
    }
}

#[test]
fn the_noise_value_and_the_listening_modes_never_meet_on_one_model() {
    for model in WRITTEN_SOMEWHERE {
        let has = model.features().expect("features");
        assert!(
            has.anr == Access::No || has.modes == Access::No,
            "{model:?}"
        );
    }
    let qc35 = Model::Qc35.features().expect("features");
    assert!(!qc35.questions().contains(&Question::Mode));
    assert!(qc35.questions().contains(&Question::Anr));
}
