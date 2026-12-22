use super::*;
use crate::captures::BATTERY_ONE_FIGURE;
use crate::captures::BATTERY_RIGHT_CHARGING;

fn none_charging() -> Value {
    json!({"left": false, "right": false, "case": false, "single": false})
}

#[test]
fn ready_earbuds_show_their_battery_and_no_control_not_yet_read() {
    let view = ready(FREEBUDS_5I).view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["noun"], "earbuds");
    let battery = json!({"left": 100, "right": 100, "case": 84, "single": null});
    assert_eq!(view["battery"], battery);
    assert_eq!(view["charging"], none_charging());
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["menus"], json!({}));
    assert_eq!(view["switches"], json!({}));
    assert_eq!(view["about"], json!([]));
    assert_eq!(view["refused"], Value::Null);
}

#[test]
fn a_battery_reply_with_one_figure_shows_as_the_single_battery() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    hear_tlvs(&mut buds, ids::BATTERY_READ, &[(1, &[80])]);
    let view = buds.view();
    assert_eq!(view["link"], "ready");
    let battery = json!({"left": null, "right": null, "case": null, "single": 80});
    assert_eq!(view["battery"], battery);
    assert_eq!(view["charging"], none_charging());
    hear(&mut buds, BATTERY_ONE_FIGURE);
    assert_eq!(buds.view()["battery"]["single"], 64);
    assert_eq!(buds.view()["charging"], none_charging());
}

#[test]
fn a_part_is_shown_charging_only_when_the_earbuds_say_so() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    hear(&mut buds, BATTERY_RIGHT_CHARGING);
    let charging = json!({"left": false, "right": true, "case": false, "single": false});
    assert_eq!(buds.view()["charging"], charging);
    let levels: (u8, &[u8]) = (2, &[50, 60, 70]);
    hear_tlvs(&mut buds, ids::BATTERY_CHANGED, &[levels, (3, &[2, 1])]);
    assert_eq!(buds.view()["charging"], none_charging());
    hear_tlvs(&mut buds, ids::BATTERY_CHANGED, &[levels, (3, &[9, 0, 1])]);
    let case_alone = json!({"left": false, "right": false, "case": true, "single": false});
    assert_eq!(buds.view()["charging"], case_alone);
    let before_any_battery = Earbuds::of_product(SE_4_ANC).view();
    assert_eq!(before_any_battery["charging"], none_charging());
}

#[test]
fn a_model_with_one_battery_shows_the_overall_figure_whatever_else_is_sent() {
    for (product, noun) in [(FREELACE_PRO_2, "neckband"), (STUDIO, "headphones")] {
        let mut buds = Earbuds::of_product(product);
        hear(&mut buds, BATTERY_RIGHT_CHARGING);
        let view = buds.view();
        assert_eq!(view["link"], "ready", "{product}");
        assert_eq!(view["noun"], noun);
        let battery = json!({"left": null, "right": null, "case": null, "single": 64});
        assert_eq!(view["battery"], battery, "{product}");
        let charging = json!({"left": false, "right": false, "case": false, "single": true});
        assert_eq!(view["charging"], charging, "{product}");
    }
    assert_eq!(Earbuds::of_product(FREELACE_PRO).view()["noun"], "neckband");
}

#[test]
fn every_control_appears_once_its_read_is_answered() {
    let view = answered_all(FREEBUDS_5I).view();
    assert_eq!(view["noise"]["chosen"], "anc");
    let menus = view["menus"].as_object().expect("menus");
    let mut shown: Vec<&str> = menus.keys().map(String::as_str).collect();
    shown.sort_unstable();
    let every = [
        "anc_level",
        "double_tap",
        "eq",
        "long_tap",
        "noise_cycle",
        "swipe",
        "triple_tap",
    ];
    assert_eq!(shown, every);
    let switches = json!({"auto_pause": false, "low_latency": false, "sound_quality": false});
    assert_eq!(view["switches"], switches);
    assert_eq!(view["about"][0]["value"], "1.0.1.129");
}

#[test]
fn a_model_without_a_control_leaves_it_out_even_if_the_device_reports_it() {
    let reads = [
        Read::Noise,
        Read::AutoPause,
        Read::SoundQuality,
        Read::Equalizer,
        Read::Gesture(Gesture::Swipe),
    ];
    let mut studio = ready(STUDIO);
    for read in reads {
        hear(&mut studio, &answer_to(read));
    }
    assert_eq!(studio.view()["noun"], "headphones");
    assert_eq!(studio.view()["noise"], Value::Null);
    assert_eq!(studio.view()["menus"], json!({}));
    assert_eq!(studio.view()["switches"], json!({}));
    let mut se = ready(SE_4_ANC);
    for read in reads {
        hear(&mut se, &answer_to(read));
    }
    assert_eq!(se.view()["switches"], json!({}));
    assert_eq!(se.view()["menus"]["swipe"], Value::Null);
}

#[test]
fn a_menu_lists_only_the_codes_the_device_offered() {
    let view = answered_all(FREEBUDS_5I).view();
    let options = |menu: &str| -> Vec<Value> {
        let options = view["menus"][menu]["parts"][0]["options"].as_array();
        let options = options.expect("options");
        options.iter().map(|option| option["key"].clone()).collect()
    };
    assert_eq!(
        options("double_tap"),
        ["play_pause", "next", "previous", "assistant"]
    );
    assert_eq!(options("triple_tap"), ["next", "previous", "off"]);
    assert_eq!(options("swipe"), ["volume", "off"]);
    assert_eq!(
        options("eq"),
        ["default", "bass_boost", "treble_boost", "voices"]
    );
}

#[test]
fn a_two_sided_gesture_has_a_part_for_each_earbud_and_swipe_has_one() {
    let view = answered_all(FREEBUDS_5I).view();
    let triple = &view["menus"]["triple_tap"]["parts"];
    assert_eq!(triple[0]["control"], "triple_tap_left");
    assert_eq!(triple[0]["name"], "Left earbud");
    assert_eq!(triple[0]["chosen"], "previous");
    assert_eq!(triple[1]["control"], "triple_tap_right");
    assert_eq!(triple[1]["chosen"], "next");
    let swipe = view["menus"]["swipe"]["parts"].as_array().expect("parts");
    assert_eq!(swipe.len(), 1);
    assert_eq!(swipe[0]["control"], "swipe");
    assert_eq!(swipe[0]["name"], "");
}

#[test]
fn a_noise_mode_nobody_named_shows_as_other() {
    let mut buds = ready(SE_4_ANC);
    hear_tlvs(&mut buds, ids::NOISE_READ, &[(1, &[0, 9])]);
    let noise = buds.view()["noise"].clone();
    assert_eq!(noise["chosen"], "other");
    assert_eq!(
        noise["options"][3],
        json!({"key": "other", "name": "Other"})
    );
}
