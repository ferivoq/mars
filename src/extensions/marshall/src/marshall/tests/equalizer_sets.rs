use super::*;

fn headphones_with_bands_read() -> Marshall {
    let accessory = ready(HEADPHONES);
    assert_eq!(accessory.view()["eq_bands"][0]["value"], 5);
    accessory
}

#[test]
fn a_preset_goes_to_the_slot_that_is_on_and_the_other_slots_stay() {
    let mut accessory = headphones_with_bands_read();
    let sent = apply(&mut accessory, "eq", &json!("pop"));
    assert_eq!(sent, write(NEW_EQUALIZER, &[1, 1, 4]));
    let view = accessory.view();
    assert_eq!(view["eq"]["chosen"], "pop");
    assert_eq!(view["eq_slot"]["chosen"], "2");
    assert_eq!(view["eq_bands"], Value::Null);
    assert!(accessory.to_ask().is_empty());
    let sent = apply(&mut accessory, "eq_slot", &json!("3"));
    assert_eq!(sent, write(NEW_EQUALIZER, &[0, 2]));
    assert_eq!(accessory.view()["eq"]["chosen"], "jazz");
    let sent = apply(&mut accessory, "eq_slot", &json!("2"));
    assert_eq!(sent, write(NEW_EQUALIZER, &[0, 1]));
    assert_eq!(accessory.view()["eq"]["chosen"], "pop");
}

#[test]
fn the_equalizer_without_a_value_heard_is_not_ready() {
    let parts = with(HEADPHONES, unreadable(NEW_EQUALIZER, PUSHED));
    let accessory = ready(&parts);
    assert_eq!(set(&accessory, "eq", &json!("pop")), Err(Refused::NotReady));
    assert_eq!(
        set(&accessory, "eq_slot", &json!("1")),
        Err(Refused::NotReady)
    );
    assert_eq!(
        set(&accessory, "eq_band_1", &json!(1)),
        Err(Refused::NotReady)
    );
    let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, &[9, 9, 9]));
    let accessory = ready(&parts);
    assert_eq!(set(&accessory, "eq", &json!("pop")), Err(Refused::NotReady));
}

#[test]
fn an_equalizer_read_back_is_owed_where_the_device_does_not_push_it() {
    let parts = [part(OLD_EQUALIZER, SET, &[1, 2, 7])];
    let mut accessory = ready(&parts);
    let sent = apply(&mut accessory, "eq", &json!("metal"));
    assert_eq!(sent, write(OLD_EQUALIZER, &[1, 1, 3]));
    assert_eq!(accessory.view()["eq"]["chosen"], "metal");
    assert_eq!(owed(&accessory), [OLD_EQUALIZER]);
}

#[test]
fn the_first_slot_of_the_first_scheme_takes_no_preset() {
    let parts = [part(OLD_EQUALIZER, PUSHED, &[0, 2, 7])];
    let mut accessory = ready(&parts);
    assert_eq!(
        set(&accessory, "eq", &json!("rock")),
        Err(Refused::NotWhile("the first equalizer is picked"))
    );
    let sent = apply(&mut accessory, "eq_slot", &json!("3"));
    assert_eq!(sent, write(OLD_EQUALIZER, &[0, 2]));
    let sent = apply(&mut accessory, "eq", &json!("rock"));
    assert_eq!(sent, write(OLD_EQUALIZER, &[1, 2, 2]));
}

#[test]
fn a_preset_or_slot_the_device_does_not_offer_is_a_bad_value() {
    let boosts: &[u8] = &[0xff, 2, 0, 1, 0, 5, 3];
    let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, boosts));
    let accessory = ready(&parts);
    let presets = "one of flat, bass_boost, mid_boost, treble_boost, mid_reduction";
    assert_eq!(
        set(&accessory, "eq", &json!("custom")),
        Err(bad("eq", presets))
    );
    assert_eq!(
        set(&accessory, "eq", &json!("rock")),
        Err(bad("eq", presets))
    );
    assert_eq!(
        set(&accessory, "eq_slot", &json!("3")),
        Err(bad("eq_slot", "one of 1, 2"))
    );
}

#[test]
fn one_custom_band_is_written_with_the_other_four_as_heard_last() {
    let mut accessory = headphones_with_bands_read();
    let sent = apply(&mut accessory, "eq_band_3", &json!(10));
    assert_eq!(sent, write(NEW_CUSTOM_EQ, &[5, 5, 10, 7, 8]));
    assert_eq!(owed(&accessory), [NEW_CUSTOM_EQ]);
    let sent = apply(&mut accessory, "eq_band_5", &json!(0));
    assert_eq!(sent, write(NEW_CUSTOM_EQ, &[5, 5, 10, 7, 0]));
    assert_eq!(accessory.view()["eq_bands"][2]["value"], 10);
    assert_eq!(accessory.view()["eq_bands"][4]["value"], 0);
}

#[test]
fn a_custom_band_is_refused_while_the_preset_is_another_or_the_bands_were_not_heard() {
    let mut accessory = headphones_with_bands_read();
    apply(&mut accessory, "eq", &json!("flat"));
    assert_eq!(
        set(&accessory, "eq_band_1", &json!(3)),
        Err(Refused::NotWhile("the equalizer preset is not Custom"))
    );
    let parts = with(HEADPHONES, unreadable(NEW_CUSTOM_EQ, SET));
    let accessory = ready(&parts);
    assert_eq!(
        set(&accessory, "eq_band_1", &json!(3)),
        Err(Refused::NotReady)
    );
}
