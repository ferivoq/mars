use super::*;

#[test]
fn showing_the_page_reads_again_what_the_device_does_not_push() {
    let mut accessory = ready(SMALL_SPEAKER);
    assert_eq!(show_page(&mut accessory), [OLD_TONE, BATTERY]);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["tone"]["chosen"], "marshall");
    assert_eq!(view["battery"], battery(Some(80)));
    let changed = with(SMALL_SPEAKER, part(OLD_TONE, SET, &[0]));
    let changed = with(&changed, part(BATTERY, READ, &[75]));
    assert_eq!(answer(&mut accessory, &changed).len(), 2);
    let view = accessory.view();
    assert_eq!(view["tone"]["chosen"], "voice");
    assert_eq!(view["battery"], battery(Some(75)));
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn a_read_again_that_fails_keeps_the_value_on_show() {
    let mut accessory = ready(SMALL_SPEAKER);
    show_page(&mut accessory);
    let silent = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    answer(&mut accessory, &silent);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["tone"]["chosen"], "marshall");
    assert_eq!(show_page(&mut accessory)[0], OLD_TONE);
}

#[test]
fn a_read_that_failed_is_tried_again_when_the_page_is_shown() {
    let silent = with(SMALL_SPEAKER, unreadable(OLD_STACK, PUSHED));
    let mut accessory = ready(&silent);
    assert_eq!(accessory.view()["switches"], json!({}));
    assert!(show_page(&mut accessory).contains(&OLD_STACK));
    answer(&mut accessory, SMALL_SPEAKER);
    assert_eq!(accessory.view()["switches"], json!({"stack": false}));
    assert!(!show_page(&mut accessory).contains(&OLD_STACK));
}

#[test]
fn showing_the_page_reads_the_custom_bands_again_before_one_is_written() {
    let mut accessory = ready(HEADPHONES);
    let again = show_page(&mut accessory);
    assert!(again.contains(&NEW_CUSTOM_EQ));
    assert!(!again.contains(&NEW_EQUALIZER));
    assert_eq!(accessory.view()["eq_bands"][0]["value"], 5);
    let changed = with(HEADPHONES, part(NEW_CUSTOM_EQ, SET, &[1, 2, 3, 4, 5]));
    answer(&mut accessory, &changed);
    assert_eq!(accessory.view()["eq_bands"][0]["value"], 1);
    let sent = apply(&mut accessory, "eq_band_5", &json!(9));
    assert_eq!(sent, write(NEW_CUSTOM_EQ, &[1, 2, 3, 4, 9]));
}

#[test]
fn the_custom_bands_are_not_read_again_while_another_preset_is_on() {
    let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, SLOTS_ON_JAZZ));
    let mut accessory = ready(&parts);
    assert!(!show_page(&mut accessory).contains(&NEW_CUSTOM_EQ));
}

#[test]
fn an_equalizer_that_arrives_as_custom_reads_the_bands_again() {
    let mut accessory = ready(HEADPHONES);
    hear(&mut accessory, NEW_EQUALIZER, SLOTS_ON_JAZZ);
    assert!(accessory.to_ask().is_empty());
    hear(&mut accessory, NEW_EQUALIZER, SLOTS_ON_CUSTOM);
    assert_eq!(owed(&accessory), [NEW_CUSTOM_EQ]);
    assert_eq!(accessory.view()["eq_bands"][0]["value"], 5);
    let changed = with(HEADPHONES, part(NEW_CUSTOM_EQ, SET, &[0, 0, 0, 0, 0]));
    assert_eq!(answer(&mut accessory, &changed), [NEW_CUSTOM_EQ]);
    assert_eq!(accessory.view()["eq_bands"][0]["value"], 0);
}

#[test]
fn picking_custom_reads_the_bands_again() {
    let mut accessory = ready(HEADPHONES);
    apply(&mut accessory, "eq", &json!("pop"));
    assert!(accessory.to_ask().is_empty());
    let sent = apply(&mut accessory, "eq", &json!("custom"));
    assert_eq!(sent, write(NEW_EQUALIZER, &[1, 1, 1]));
    assert_eq!(owed(&accessory), [NEW_CUSTOM_EQ]);
}

#[test]
fn a_write_that_may_not_have_arrived_is_read_back_even_where_the_device_pushes() {
    let mut accessory = ready(HEADPHONES);
    let request = set(&accessory, "noise", &json!("off")).expect("a request");
    accessory.unsure_of(request);
    assert_eq!(owed(&accessory), [NEW_NOISE]);
    assert_eq!(accessory.view()["noise"]["chosen"], "anc");
    let changed = with(HEADPHONES, part(NEW_NOISE, PUSHED, &[0]));
    assert_eq!(answer(&mut accessory, &changed), [NEW_NOISE]);
    assert_eq!(accessory.view()["noise"]["chosen"], "off");
}

#[test]
fn showing_the_page_while_the_first_reads_are_out_asks_nothing_twice() {
    let mut accessory = present(SMALL_SPEAKER);
    for request in accessory.to_ask() {
        accessory.sent(request);
    }
    assert!(show_page(&mut accessory).is_empty());
}
