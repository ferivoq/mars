use super::*;

#[test]
fn a_tone_is_written_as_its_byte_and_read_back_since_nothing_pushes_it() {
    let mut accessory = ready(SMALL_SPEAKER);
    let sent = apply(&mut accessory, "tone", &json!("push"));
    assert_eq!(sent, write(OLD_TONE, &[2]));
    assert_eq!(accessory.view()["tone"]["chosen"], "push");
    assert_eq!(owed(&accessory), [OLD_TONE]);
    let parts = with(SMALL_SPEAKER, part(OLD_TONE, SET, &[0]));
    assert_eq!(answer(&mut accessory, &parts), [OLD_TONE]);
    assert_eq!(accessory.view()["tone"]["chosen"], "voice");
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn every_tone_has_the_byte_measured_on_a_speaker() {
    for (key, byte) in [("voice", 0), ("marshall", 1), ("push", 2)] {
        let mut accessory = ready(SMALL_SPEAKER);
        let sent = apply(&mut accessory, "tone", &json!(key));
        assert_eq!(sent, write(OLD_TONE, &[byte]));
    }
}

#[test]
fn a_tone_nobody_knows_can_still_be_set_to_one_that_is_known() {
    let parts = with(SMALL_SPEAKER, part(OLD_TONE, SET, &[7]));
    let mut accessory = ready(&parts);
    let sent = apply(&mut accessory, "tone", &json!("marshall"));
    assert_eq!(sent, write(OLD_TONE, &[1]));
}

#[test]
fn stack_mode_is_started_and_stopped_and_not_read_back_since_it_is_pushed() {
    let mut accessory = ready(SMALL_SPEAKER);
    let sent = apply(&mut accessory, "stack", &json!(true));
    assert_eq!(sent, write(OLD_STACK, &[1]));
    assert_eq!(accessory.view()["switches"], json!({"stack": true}));
    assert!(accessory.to_ask().is_empty());
    let sent = apply(&mut accessory, "stack", &json!(false));
    assert_eq!(sent, write(OLD_STACK, &[0]));
    assert_eq!(accessory.view()["switches"], json!({"stack": false}));
}

#[test]
fn the_next_set_of_stack_mode_clears_the_refusal_and_a_new_failure_brings_it_back() {
    let mut accessory = ready(SMALL_SPEAKER);
    apply(&mut accessory, "stack", &json!(true));
    hear(&mut accessory, OLD_STACK, &[3]);
    assert_eq!(accessory.view()["refused"]["control"], "stack");
    assert_eq!(accessory.view()["switches"], json!({"stack": false}));
    let sent = apply(&mut accessory, "stack", &json!(true));
    assert_eq!(sent, write(OLD_STACK, &[1]));
    assert_eq!(accessory.view().get("refused"), None);
    hear(&mut accessory, OLD_STACK, &[3]);
    assert_eq!(
        accessory.view()["refused"]["message"],
        "Stack mode didn't start"
    );
}

#[test]
fn bass_and_treble_are_each_written_with_the_other_as_heard_last() {
    let mut accessory = ready(HOME_SPEAKER);
    let sent = apply(&mut accessory, "bass", &json!(9));
    assert_eq!(
        sent,
        write(NEW_TWO_BAND, &[9, 0xff, 0xff, 0xff, 6, 0, 0, 0])
    );
    hear(&mut accessory, NEW_TWO_BAND, &[9, 0xff, 0xff, 0xff, 2]);
    let sent = apply(&mut accessory, "treble", &json!(0));
    assert_eq!(
        sent,
        write(NEW_TWO_BAND, &[9, 0xff, 0xff, 0xff, 0, 0, 0, 0])
    );
    let view = accessory.view();
    assert_eq!(view["bass"]["value"], 9);
    assert_eq!(view["treble"]["value"], 0);
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn bass_and_treble_without_a_value_heard_are_not_ready() {
    let parts = with(HOME_SPEAKER, part(NEW_TWO_BAND, PUSHED, &[4, 5, 5, 5, 6]));
    let accessory = ready(&parts);
    assert_eq!(set(&accessory, "bass", &json!(3)), Err(Refused::NotReady));
    let parts = with(HOME_SPEAKER, unreadable(NEW_TWO_BAND, PUSHED));
    let accessory = ready(&parts);
    assert_eq!(set(&accessory, "treble", &json!(3)), Err(Refused::NotReady));
}

#[test]
fn a_placement_and_night_mode_are_written_to_the_new_family() {
    let mut accessory = ready(HOME_SPEAKER);
    let sent = apply(&mut accessory, "placement", &json!("edge_open"));
    assert_eq!(sent, write(NEW_PLACEMENT, &[2]));
    assert_eq!(owed(&accessory), [NEW_PLACEMENT]);
    let sent = apply(&mut accessory, "night_mode", &json!(true));
    assert_eq!(sent, write(NEW_NIGHT_MODE, &[1]));
    assert_eq!(accessory.view()["switches"], json!({"night_mode": true}));
}

#[test]
fn a_noise_mode_and_the_level_of_the_mode_that_is_on_are_written() {
    let mut accessory = ready(HEADPHONES);
    let sent = apply(&mut accessory, "anc_level", &json!(100));
    assert_eq!(sent, write(NEW_CANCELLING, &[100]));
    assert_eq!(
        set(&accessory, "transparency_level", &json!(10)),
        Err(Refused::NotWhile("transparency is off"))
    );
    let sent = apply(&mut accessory, "noise", &json!("transparency"));
    assert_eq!(sent, write(NEW_NOISE, &[2]));
    let sent = apply(&mut accessory, "transparency_level", &json!(0));
    assert_eq!(sent, write(NEW_TRANSPARENCY, &[0]));
    assert_eq!(
        set(&accessory, "anc_level", &json!(10)),
        Err(Refused::NotWhile("noise cancellation is off"))
    );
    let sent = apply(&mut accessory, "noise", &json!("off"));
    assert_eq!(sent, write(NEW_NOISE, &[0]));
}

#[test]
fn battery_preservation_is_written_as_one_byte_and_held_in_the_third() {
    let mut accessory = ready(HEADPHONES);
    let sent = apply(&mut accessory, "battery_preservation", &json!("max"));
    assert_eq!(sent, write(PRESERVATION, &[3]));
    assert_eq!(accessory.view()["battery_preservation"]["chosen"], "max");
    assert_eq!(owed(&accessory), [PRESERVATION]);
    let sent = apply(&mut accessory, "touch_lock", &json!(false));
    assert_eq!(sent, write(NEW_TOUCH_LOCK, &[0]));
    assert_eq!(accessory.view()["switches"], json!({"touch_lock": false}));
}

#[test]
fn a_value_of_the_wrong_kind_or_range_is_refused() {
    let headphones = ready(HEADPHONES);
    let speaker = ready(HOME_SPEAKER);
    let small = ready(SMALL_SPEAKER);
    let level = "a level from 0 to 100";
    let band = "a level from 0 to 10";
    let refusals = [
        (
            &small,
            "tone",
            json!("loud"),
            "one of marshall, push, voice",
        ),
        (&small, "tone", json!(1), "one of marshall, push, voice"),
        (&small, "stack", json!("on"), "true or false"),
        (
            &headphones,
            "noise",
            json!("wind"),
            "one of anc, transparency, off",
        ),
        (&headphones, "anc_level", json!(101), level),
        (&headphones, "anc_level", json!(-1), level),
        (&headphones, "anc_level", json!("high"), level),
        (&headphones, "eq_band_1", json!(11), band),
        (&headphones, "touch_lock", json!(1), "true or false"),
        (
            &headphones,
            "battery_preservation",
            json!(3),
            "one of none, standard, medium, max",
        ),
        (&speaker, "bass", json!(11), band),
        (&speaker, "treble", json!(2.5), band),
    ];
    for (accessory, control, value, takes) in refusals {
        let refused = set(accessory, control, &value);
        assert_eq!(refused, Err(bad(control, takes)), "{control} {value}");
    }
}

#[test]
fn a_control_the_device_lacks_is_refused_as_not_on_this_model() {
    let accessory = ready(SMALL_SPEAKER);
    for control in [
        "noise",
        "anc_level",
        "bass",
        "eq",
        "eq_slot",
        "eq_band_2",
        "placement",
    ] {
        let refused = set(&accessory, control, &json!(1));
        assert_eq!(refused, Err(Refused::NotOnThisModel(control)));
    }
    assert_eq!(Marshall::control("volume"), None);
    assert_eq!(Marshall::control("eq_band_6"), None);
}

#[test]
fn every_control_word_names_its_own_control() {
    let words = [
        "tone",
        "noise",
        "anc_level",
        "transparency_level",
        "bass",
        "treble",
        "eq",
        "eq_slot",
        "eq_band_1",
        "eq_band_2",
        "eq_band_3",
        "eq_band_4",
        "eq_band_5",
        "placement",
        "battery_preservation",
        "stack",
        "night_mode",
        "touch_lock",
    ];
    for word in words {
        let control = Marshall::control(word).expect("a control");
        assert_eq!(control.word(), word);
    }
}
