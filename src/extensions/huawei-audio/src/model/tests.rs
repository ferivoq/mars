use super::*;
use crate::earbuds::Control;

const SE_4_ANC: &str = "huawei-freebuds-se-4-anc";
const FREELACE_PRO: &str = "huawei-freelace-pro";
const STUDIO: &str = "huawei-freebuds-studio";
const FREELACE_PRO_2: &str = "huawei-freelace-pro-2";
const LISTED_PRODUCTS: [&str; 18] = [
    "huawei-freebuds-5i",
    "huawei-freebuds-6i",
    "huawei-freebuds-7i",
    SE_4_ANC,
    "huawei-freebuds-pro-5",
    "huawei-freebuds-pro-4",
    "huawei-freeclip",
    "huawei-freeclip-2",
    "huawei-freebuds-4i",
    "huawei-freebuds-se-2",
    "huawei-freebuds-se",
    FREELACE_PRO_2,
    "honor-earbuds-s2",
    "huawei-freebuds-pro",
    "honor-earbuds-2-lite",
    "huawei-freebuds-7",
    STUDIO,
    FREELACE_PRO,
];

fn features(product: &str) -> Features {
    Features::of_product(product)
}

fn keys_of(levels: &[Choice<u8>]) -> Vec<&str> {
    levels.iter().map(|level| level.key).collect()
}

#[test]
fn the_se_4_anc_has_four_levels_voice_boost_and_low_latency_but_no_swipe() {
    let se = features(SE_4_ANC);
    let noise = se.noise.expect("noise control");
    assert_eq!(
        keys_of(noise.anc_levels),
        ["dynamic", "cozy", "general", "ultra"]
    );
    assert_eq!(keys_of(noise.awareness_levels), ["normal", "voice_boost"]);
    assert_eq!(se.sides_of(Gesture::Swipe), None);
    assert_eq!(se.sides_of(Gesture::NoiseCycle), Some(Sides::LeftAndRight));
    assert_eq!(se.switches, [Switch::LowLatency]);
}

#[test]
fn a_model_with_nothing_confirmed_has_battery_and_about_only() {
    let products = [
        "huawei-freebuds-pro-3",
        "huawei-freebuds-pro-2",
        STUDIO,
        "huawei-freebuds-4",
        "huawei-freebuds-6",
        "",
    ];
    for product in products {
        let has = features(product);
        assert_eq!(has.reads(), [Read::Battery, Read::About], "{product}");
        assert_eq!(has.noise, None, "{product}");
    }
}

#[test]
fn the_freelace_pro_has_battery_and_about_after_a_quiet_time_of_2_seconds() {
    let lace = features(FREELACE_PRO);
    assert_eq!(lace.reads(), [Read::Battery, Read::About]);
    assert_eq!(lace.quiet_time, Some(Duration::from_secs(2)));
}

#[test]
fn no_other_model_has_a_quiet_time() {
    let others = LISTED_PRODUCTS.into_iter().chain(["", "huawei-freearc"]);
    for product in others.filter(|product| *product != FREELACE_PRO) {
        assert_eq!(features(product).quiet_time, None, "{product}");
    }
}

#[test]
fn the_studio_is_called_headphones_a_freelace_a_neckband_and_the_rest_earbuds() {
    let unlisted = ["", "huawei-freebuds-6", "huawei-freearc"];
    for product in LISTED_PRODUCTS.into_iter().chain(unlisted) {
        let noun = match product {
            STUDIO => "headphones",
            FREELACE_PRO | FREELACE_PRO_2 => "neckband",
            _ => "earbuds",
        };
        assert_eq!(features(product).noun, noun, "{product}");
    }
}

#[test]
fn only_the_studio_and_the_freelace_pro_2_have_one_battery() {
    let unlisted = ["", "huawei-freebuds-6"];
    for product in LISTED_PRODUCTS.into_iter().chain(unlisted) {
        let one = product == STUDIO || product == FREELACE_PRO_2;
        assert_eq!(features(product).single_battery, one, "{product}");
    }
}

#[test]
fn of_the_models_with_no_driver_of_their_own_only_the_freebuds_6_loses_its_controls() {
    let pro_4 = features("huawei-freebuds-pro-4");
    assert!(pro_4.noise.is_some());
    assert_eq!(pro_4.switches, [Switch::LowLatency]);
    let clip = features("huawei-freeclip");
    assert_eq!(clip.noise, None);
    assert_eq!(clip.sides_of(Gesture::Swipe), Some(Sides::BothAsOne));
    let lite = features("honor-earbuds-2-lite");
    assert_eq!(lite.reads(), [Read::Battery, Read::About, Read::Noise]);
    let six = features("huawei-freebuds-6");
    assert_eq!(six, features(""));
    assert_eq!(six.reads(), [Read::Battery, Read::About]);
}

#[test]
fn reads_go_battery_about_noise_switches_equalizer_then_gestures() {
    let reads = [
        Read::Battery,
        Read::About,
        Read::Noise,
        Read::LowLatency,
        Read::SoundQuality,
        Read::AutoPause,
        Read::Equalizer,
        Read::Gesture(Gesture::DoubleTap),
        Read::Gesture(Gesture::TripleTap),
        Read::Gesture(Gesture::LongTap),
        Read::Gesture(Gesture::NoiseCycle),
        Read::Gesture(Gesture::Swipe),
    ];
    assert_eq!(features("huawei-freebuds-5i").reads(), reads);
}

#[test]
fn every_gesture_side_a_model_lists_has_a_word_that_names_it_back() {
    for product in LISTED_PRODUCTS {
        for (gesture, sides) in features(product).gestures {
            for side in sides.each() {
                let control = Control::Gesture(*gesture, *side);
                assert!(!control.word().is_empty(), "{product} {control:?}");
                assert_eq!(
                    Control::from_word(control.word()),
                    Some(control),
                    "{product}"
                );
            }
        }
    }
}
