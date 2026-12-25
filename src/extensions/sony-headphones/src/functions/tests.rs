use super::*;

const XM3_ONE: [u8; 19] = [
    0x11, 0xc1, 0x12, 0x13, 0x14, 0x30, 0x71, 0x62, 0x81, 0x42, 0x41, 0x51, 0xa1, 0xe1, 0xe2, 0xd1,
    0xd2, 0xf4, 0x39,
];
const XM5_ONE: [u8; 46] = [
    0x10, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x23, 0x25, 0x11, 0x27, 0x29, 0x2a, 0x92, 0x50, 0x6b,
    0x70, 0x90, 0xa1, 0xc1, 0xc2, 0xe2, 0xf1, 0xfc, 0x93, 0xf6, 0xf9, 0xd1, 0x94, 0x40, 0x42, 0x44,
    0xff, 0x19, 0xf3, 0xe7, 0xd2, 0xfd, 0xb6, 0xb0, 0xb2, 0xb8, 0xb7, 0x34, 0xf4, 0xf5,
];
const XM5_TWO: [u8; 11] = [
    0x42, 0x53, 0x54, 0xf1, 0x60, 0x61, 0xf2, 0x63, 0xf8, 0x32, 0x31,
];

fn listing(one: &[u8], two: &[u8]) -> Functions {
    let mut functions = Functions::default();
    functions.heard(Table::One, one.to_vec());
    functions.heard(Table::Two, two.to_vec());
    functions
}

fn had(functions: &Functions, generation: Generation) -> Vec<Feature> {
    let features = Feature::all().into_iter();
    features
        .filter(|feature| functions.has(generation, *feature))
        .collect()
}

fn slot(wire: u8) -> Slot {
    Slot::from_wire(wire).expect("a general setting's slot")
}

#[test]
fn the_wh_1000xm3_list_gives_the_v1_features_it_names() {
    let functions = listing(&XM3_ONE, &[]);
    let expected = [
        Feature::Battery(Cells::Single),
        Feature::About,
        Feature::Codec,
        Feature::Noise,
        Feature::Eq,
        Feature::Upscaling,
        Feature::AutoPowerOff,
        Feature::Switches(slot(0xd1)),
        Feature::Switches(slot(0xd2)),
        Feature::VoiceGuidance,
    ];
    assert_eq!(had(&functions, Generation::V1), expected);
}

#[test]
fn the_wf_1000xm5_lists_give_the_v2_features_they_name() {
    let functions = listing(&XM5_ONE, &XM5_TWO);
    let expected = [
        Feature::Battery(Cells::Pair),
        Feature::Battery(Cells::Case),
        Feature::About,
        Feature::Codec,
        Feature::Noise,
        Feature::Eq,
        Feature::Upscaling,
        Feature::AutoPowerOff,
        Feature::Switches(slot(0xd1)),
        Feature::Switches(slot(0xd2)),
        Feature::VoiceGuidance,
        Feature::VoiceGuidanceVolume,
        Feature::SpeakToChat,
        Feature::PauseWhenTakenOff,
    ];
    assert_eq!(had(&functions, Generation::V2), expected);
}

#[test]
fn voice_guidance_without_the_volume_function_has_no_volume() {
    let functions = listing(&[], &[0x41]);
    assert!(functions.has(Generation::V2, Feature::VoiceGuidance));
    assert!(!functions.has(Generation::V2, Feature::VoiceGuidanceVolume));
}

#[test]
fn a_fourth_general_setting_exists_only_on_v2() {
    let functions = listing(&[0xd4], &[]);
    let fourth = Feature::Switches(slot(0xd4));
    assert!(!functions.has(Generation::V1, fourth));
    assert!(functions.has(Generation::V2, fourth));
}

#[test]
fn the_battery_question_is_the_plain_one_before_the_threshold_one() {
    let asked = |listed: &[u8], cells| listing(listed, &[]).gauge(Generation::V2, cells);
    let gauge = |cells, with_threshold| {
        Some(Gauge::V2 {
            cells,
            with_threshold,
        })
    };
    for (cells, plain) in [
        (Cells::Single, 0x20),
        (Cells::Pair, 0x21),
        (Cells::Case, 0x22),
    ] {
        assert_eq!(asked(&[plain], cells), gauge(cells, false));
        assert_eq!(asked(&[plain | 0x08], cells), gauge(cells, true));
        assert_eq!(asked(&[plain | 0x08, plain], cells), gauge(cells, false));
        assert_eq!(asked(&[], cells), None);
    }
}

#[test]
fn the_v1_battery_question_follows_the_listed_function() {
    let functions = listing(&[0x15, 0x18], &[]);
    let asked = |cells| functions.gauge(Generation::V1, cells);
    assert_eq!(asked(Cells::Single), None);
    assert_eq!(asked(Cells::Pair), Some(Gauge::V1(Cells::Pair)));
    assert_eq!(asked(Cells::Case), Some(Gauge::V1(Cells::Case)));
}

#[test]
fn nothing_is_known_until_the_first_table_is_heard() {
    let mut functions = Functions::default();
    assert!(!functions.known());
    functions.heard(Table::Two, XM5_TWO.to_vec());
    assert!(!functions.known());
    functions.heard(Table::One, Vec::new());
    assert!(functions.known());
}

#[test]
fn the_19_products_with_a_source_are_known_and_no_other() {
    let sourced = [
        "sony-wh-1000xm2",
        "sony-wh-1000xm3",
        "sony-wh-1000xm4",
        "sony-wh-1000xm5",
        "sony-wh-1000xm6",
        "sony-wf-1000xm3",
        "sony-wf-1000xm4",
        "sony-wf-1000xm5",
        "sony-linkbuds",
        "sony-linkbuds-s",
        "sony-wf-c500",
        "sony-wf-c510",
        "sony-wf-c700n",
        "sony-wf-c710n",
        "sony-wh-ch720n",
        "sony-ult-wear-wh-ult900n",
        "sony-wf-sp800n",
        "sony-wi-sp600n",
        "sony-wi-c100",
    ];
    assert!(sourced.into_iter().all(has_a_source));
    assert!(!has_a_source("sony-wh-ch520"));
    assert!(!has_a_source(""));
}
