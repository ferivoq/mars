use super::*;
use crate::captures::bytes;

fn framed(request: Request) -> Vec<u8> {
    Headset::framed(request).expect("a request that may be sent")
}

#[test]
fn a_mode_switch_answered_with_result_is_read_back_at_once_and_shown_once_reported() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    let options = json!([{"key": "quiet", "name": "Quiet"}, {"key": "aware", "name": "Aware"}]);
    assert_eq!(
        headset.view()["mode"],
        json!({"chosen": "aware", "options": options})
    );
    let switch = set(&mut headset, Control::Mode, &json!("quiet"));
    assert_eq!(framed(switch), bytes("1f 03 05 02 00 00"));
    assert_eq!(headset.view()["mode"]["chosen"], "aware");
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, MODE_RESULT);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Mode)]);
    hear(&mut headset, MODE_QUIET);
    assert_eq!(headset.view()["mode"]["chosen"], "quiet");
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.wake_at(), None);
}

#[test]
fn a_mode_the_table_does_not_offer_is_shown_as_other_and_cannot_be_asked_for() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    hear(&mut headset, captures::QC45_MODE_CUSTOM);
    let view = headset.view();
    let mode = &view["mode"];
    assert_eq!(mode["chosen"], "other");
    assert_eq!(mode["options"][2], json!({"key": "other", "name": "Other"}));
    for asked in [json!("other"), json!("mode_2"), json!(0)] {
        let refused = headset.set_request(Control::Mode, &asked);
        let takes = "one of quiet, aware".to_string();
        assert_eq!(
            refused,
            Err(Refused::BadValue {
                control: "mode",
                takes
            })
        );
    }
}

#[test]
fn a_qc35_noise_value_is_held_once_reported_and_a_refusal_says_why() {
    let mut headset = linked(Model::Qc35, &QC35_ANSWERS);
    let options = json!([
        {"key": "off", "name": "Off"},
        {"key": "mode_1", "name": "Mode 1"},
        {"key": "mode_3", "name": "Mode 3"},
    ]);
    assert_eq!(
        headset.view()["anr"],
        json!({"chosen": "mode_1", "options": options})
    );
    let asked = set(&mut headset, Control::Anr, &json!("mode_3"));
    assert_eq!(framed(asked), bytes("01 06 02 01 03"));
    assert_eq!(headset.view()["anr"]["chosen"], "mode_1");
    hear(&mut headset, captures::QC35_ANR_SET);
    hear(&mut headset, captures::QC35_ANR_SET);
    assert_eq!(headset.view()["anr"]["chosen"], "mode_3");
    assert!(headset.set_request(Control::Anr, &json!("mode_2")).is_err());
    headset.sent(Request::Anr(2));
    hear(&mut headset, captures::QC35_ANR_REFUSED);
    let view = headset.view();
    let message = "The headphones don't allow that value right now";
    let refused = json!({"control": "anr", "message": message});
    assert_eq!(view["refused"], refused);
    assert_eq!(view["anr"]["chosen"], "mode_3");
    set(&mut headset, Control::SelfVoice, &json!("low"));
    assert_eq!(headset.view()["refused"], refused);
    set(&mut headset, Control::Anr, &json!("off"));
    assert_eq!(headset.view()["refused"], Value::Null);
}

#[test]
fn a_refusal_with_a_code_that_has_no_plain_words_carries_no_message() {
    let mut headset = linked(Model::Qc35, &QC35_ANSWERS);
    set(&mut headset, Control::Anr, &json!("off"));
    hear(&mut headset, "01 06 04 01 08");
    let refused = json!({"control": "anr", "message": null});
    assert_eq!(headset.view()["refused"], refused);
    set(&mut headset, Control::Anr, &json!("off"));
    hear(&mut headset, "01 06 04 01 05");
    let message = "Only the Bose app can change this on the headphones";
    assert_eq!(headset.view()["refused"]["message"], message);
}

#[test]
fn an_error_nobody_asked_a_set_for_is_no_refusal() {
    let mut headset = linked(Model::Qc35, &QC35_ANSWERS);
    hear(&mut headset, captures::QC35_NO_MODES);
    hear(&mut headset, captures::FUNCTION_MISSING);
    assert_eq!(headset.view()["refused"], Value::Null);
}

#[test]
fn switching_the_700_on_writes_again_until_the_held_step_is_back() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    let view = headset.view();
    assert_eq!(view["switches"], json!({"noise_cancelling": false}));
    assert_eq!(view["cnc_level"], Value::Null);
    let on = set(&mut headset, Control::NoiseCancelling, &json!(true));
    assert_eq!(framed(on), bytes("01 05 02 02 04 01"));
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, captures::NC700_CNC_PRESET);
    assert_eq!(headset.view()["cnc_level"], json!({"value": 7, "max": 10}));
    assert_eq!(ask(&mut headset), [on]);
    hear(&mut headset, captures::NC700_CNC_ON);
    assert!(headset.to_ask().is_empty());
    let view = headset.view();
    assert_eq!(view["switches"], json!({"noise_cancelling": true}));
    assert_eq!(view["cnc_level"], json!({"value": 6, "max": 10}));
}

#[test]
fn the_700_is_written_three_times_at_most_for_one_change() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    set(&mut headset, Control::NoiseCancelling, &json!(true));
    for _ in 1..CNC_WRITES_AT_MOST {
        hear(&mut headset, captures::NC700_CNC_PRESET);
        assert_eq!(ask(&mut headset).len(), 1);
    }
    hear(&mut headset, captures::NC700_CNC_PRESET);
    assert!(headset.to_ask().is_empty());
}

#[test]
fn the_700s_level_is_set_while_noise_cancelling_is_on_and_counts_down_to_the_step() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    let off = headset.set_request(Control::CncLevel, &json!(3));
    assert_eq!(off, Err(Refused::NotWhile("noise cancelling is off")));
    hear(&mut headset, captures::NC700_CNC_ON);
    let level = set(&mut headset, Control::CncLevel, &json!(10));
    assert_eq!(level, Request::Cnc { step: 0, on: true });
    assert!(headset.set_request(Control::CncLevel, &json!(11)).is_err());
    let off = set(&mut headset, Control::NoiseCancelling, &json!(false));
    assert_eq!(framed(off), bytes("01 05 02 02 04 00"));
}

#[test]
fn an_equalizer_band_is_set_from_the_sliders_step_and_held_once_reported() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    let view = headset.view();
    assert_eq!(view["eq_bass"], json!({"value": 20, "max": 20}));
    assert_eq!(view["eq_treble"], json!({"value": 10, "max": 20}));
    let treble = set(&mut headset, Control::Eq(Band::Treble), &json!(11));
    assert_eq!(framed(treble), bytes("01 07 02 02 01 02"));
    assert_eq!(headset.view()["eq_treble"]["value"], 10);
    hear(&mut headset, captures::NC700_EQ_TREBLE_UP);
    assert_eq!(headset.view()["eq_treble"]["value"], 11);
    let lowest = set(&mut headset, Control::Eq(Band::Mid), &json!(0));
    assert_eq!(framed(lowest), bytes("01 07 02 02 f6 01"));
    assert!(
        headset
            .set_request(Control::Eq(Band::Mid), &json!(21))
            .is_err()
    );
}

#[test]
fn multipoint_and_self_voice_are_held_once_the_headphones_report_them() {
    let answers = [captures::ULTRA2_MULTIPOINT_ON, captures::SELF_VOICE_MEDIUM];
    let mut headset = linked(Model::Ultra2Headphones, &answers);
    let off = set(&mut headset, Control::Multipoint, &json!(false));
    assert_eq!(framed(off), bytes("01 0a 02 01 00"));
    assert_eq!(headset.view()["switches"]["multipoint"], true);
    hear(&mut headset, captures::ULTRA2_MULTIPOINT_OFF);
    assert_eq!(headset.view()["switches"]["multipoint"], false);
    assert_eq!(headset.view()["self_voice"]["chosen"], "medium");
    let low = set(&mut headset, Control::SelfVoice, &json!("low"));
    assert_eq!(framed(low), bytes("01 0b 02 02 01 03"));
    assert_eq!(headset.view()["self_voice"]["chosen"], "medium");
    hear(&mut headset, captures::SELF_VOICE_LOW);
    assert_eq!(headset.view()["self_voice"]["chosen"], "low");
}

#[test]
fn the_shortcut_takes_only_the_actions_the_700_offers_and_keeps_its_button_and_press() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    let view = headset.view();
    let shortcut = &view["shortcut"];
    let keys: Vec<&str> = shortcut["options"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|option| option["key"].as_str())
        .collect();
    assert_eq!(keys, ["battery_level", "wind_block", "spotify"]);
    assert_eq!(shortcut["chosen"], "battery_level");
    assert_eq!(shortcut["name"], "Shortcut");
    assert!(
        headset
            .set_request(Control::Shortcut, &json!("wake_word"))
            .is_err()
    );
    let spotify = set(&mut headset, Control::Shortcut, &json!("spotify"));
    assert_eq!(framed(spotify), bytes("01 09 02 03 80 05 10"));
}

#[test]
fn the_qc35_takes_its_prompts_language_auto_off_and_action_button() {
    let mut headset = linked(Model::Qc35, &QC35_ANSWERS);
    let view = headset.view();
    assert_eq!(view["switches"], json!({"voice_prompts": true}));
    assert_eq!(view["language"]["chosen"], "en_us");
    assert_eq!(view["auto_off"]["chosen"], "180");
    assert_eq!(view["shortcut"]["name"], "Action button");
    let french = set(&mut headset, Control::Language, &json!("fr"));
    assert_eq!(framed(french), bytes("01 03 02 01 22"));
    assert!(
        headset
            .set_request(Control::Language, &json!("es_es"))
            .is_err()
    );
    let quiet = set(&mut headset, Control::VoicePrompts, &json!(false));
    assert_eq!(framed(quiet), bytes("01 03 02 01 01"));
    let soon = set(&mut headset, Control::AutoOff, &json!("20"));
    assert_eq!(framed(soon), bytes("01 04 02 01 14"));
    let noise = set(
        &mut headset,
        Control::Shortcut,
        &json!("noise_cancellation"),
    );
    assert_eq!(framed(noise), bytes("01 09 02 03 10 04 02"));
}

#[test]
fn every_set_a_linked_headset_takes_is_framed_and_passes_the_never_sent_check() {
    let headsets = [
        linked(Model::Qc35, &QC35_ANSWERS),
        linked(Model::Nc700, &NC700_ANSWERS),
        linked(Model::Qc45, &QC45_ANSWERS),
    ];
    let values = [
        json!(true),
        json!(1),
        json!("off"),
        json!("quiet"),
        json!("20"),
        json!("fr"),
    ];
    let mut framed_sets = 0;
    for headset in &headsets {
        for control in Control::ALL {
            for value in &values {
                let Ok(request) = headset.set_request(control, value) else {
                    continue;
                };
                assert!(!Headset::never_sent(&framed(request)), "{request:?}");
                framed_sets += 1;
            }
        }
    }
    assert!(framed_sets > 10);
    assert!(Headset::never_sent(&bytes("04 08 05 01 01")));
    assert!(Headset::never_sent(&bytes("01 05")));
}
