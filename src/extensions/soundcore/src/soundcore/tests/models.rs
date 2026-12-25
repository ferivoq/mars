use super::*;
use crate::equalizer;

const WORDS: [&str; 10] = [
    "noise",
    "anc_scene",
    "anc_level",
    "eq",
    "adaptive_anc",
    "wind_noise",
    "vocal_mode",
    "touch_tone",
    "wear_detection",
    "wearing_tone",
];

fn plausible_values() -> Vec<Value> {
    let keys = [
        "anc",
        "transparency",
        "normal",
        "transport",
        "outdoor",
        "indoor",
    ];
    let mut values: Vec<Value> = keys.iter().map(|key| json!(key)).collect();
    values.extend(equalizer::keys().map(|key| json!(key)));
    values.extend((0..8).map(|level| json!(level)));
    values.extend([json!(true), json!(false)]);
    values
}

fn accepted_frames_may_all_be_sent(accessory: &Soundcore) -> usize {
    let mut accepted = 0;
    for word in WORDS {
        for value in plausible_values() {
            let Ok(request) = set(accessory, word, &value) else {
                continue;
            };
            let bytes = Soundcore::framed(request).expect("a frame");
            assert!(!Soundcore::never_sent(&bytes), "{word} {value}");
            accepted += 1;
        }
    }
    accepted
}

#[test]
fn every_value_a_model_accepts_makes_a_frame_that_may_be_sent() {
    for mut accessory in [life_q30(), liberty_4_nc(), liberty_3_pro()] {
        for ambient in ["anc", "transparency", "normal"] {
            apply(&mut accessory, "noise", &json!(ambient));
            assert!(accepted_frames_may_all_be_sent(&accessory) > 0);
        }
    }
    assert_eq!(accepted_frames_may_all_be_sent(&life_p3()), 0);
}

#[test]
fn every_control_word_is_known() {
    for word in WORDS {
        assert!(Soundcore::control(word).is_some(), "{word}");
    }
}

#[test]
fn no_other_word_is_a_control() {
    for word in ["", "ring", "retry", "model", "noise_scene"] {
        assert_eq!(Soundcore::control(word), None, "{word:?}");
    }
}
