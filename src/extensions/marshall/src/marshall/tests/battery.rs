use super::*;

fn in_parts(left: Option<u8>, right: Option<u8>, case: Option<u8>) -> Value {
    json!({"single": null, "left": left, "right": right, "case": case})
}

#[test]
fn earbuds_show_left_right_and_case_and_their_one_level_is_left_alone() {
    let mut accessory = present(EARBUDS);
    let read = answer(&mut accessory, EARBUDS);
    assert!(!read.contains(&BATTERY));
    for level in [RIGHT_BATTERY, LEFT_BATTERY, CASE_BATTERY] {
        assert!(read.contains(&level), "{level}");
    }
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"], in_parts(Some(60), Some(70), Some(90)));
    assert_eq!(view["charging"], not_charging());
}

#[test]
fn a_level_the_earbuds_push_replaces_the_one_on_show_and_the_one_level_never_shows() {
    let mut accessory = ready(EARBUDS);
    hear(&mut accessory, BATTERY, &[65]);
    hear(&mut accessory, LEFT_BATTERY, &[59]);
    let view = accessory.view();
    assert_eq!(view["battery"], in_parts(Some(59), Some(70), Some(90)));
}

#[test]
fn one_earbud_level_alone_means_no_single_battery() {
    let parts = with(SMALL_SPEAKER, part(CASE_BATTERY, READ, &[90]));
    let mut accessory = present(&parts);
    let read = answer(&mut accessory, &parts);
    assert!(!read.contains(&BATTERY));
    assert_eq!(accessory.view()["battery"], in_parts(None, None, Some(90)));
}

#[test]
fn an_earbud_level_that_cannot_be_read_still_means_no_single_battery() {
    let parts = with(SMALL_SPEAKER, unreadable(LEFT_BATTERY, "n"));
    let mut accessory = present(&parts);
    let read = answer(&mut accessory, &parts);
    assert_eq!(read, [OLD_TONE, OLD_STACK, FIRMWARE, MODEL]);
    assert_eq!(accessory.view()["battery"], battery(None));
}

#[test]
fn a_battery_level_that_repeats_with_no_earbud_levels_shows_no_battery() {
    let mut listed: Vec<Found> = SMALL_SPEAKER.iter().map(found).collect();
    for one in &mut listed {
        one.repeated = one.characteristic == BATTERY;
    }
    let mut accessory = Marshall::of_product("");
    accessory.received(&Heard::Present(listed));
    let read = answer(&mut accessory, SMALL_SPEAKER);
    assert_eq!(read, [OLD_TONE, OLD_STACK, FIRMWARE, MODEL]);
    hear(&mut accessory, BATTERY, &[80]);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"], battery(None));
}

#[test]
fn an_earbud_level_past_a_hundred_or_of_two_bytes_is_not_shown() {
    let parts = with(EARBUDS, part(LEFT_BATTERY, TOLD, &[101]));
    let parts = with(&parts, part(CASE_BATTERY, READ, &[90, 1]));
    let view = ready(&parts).view();
    assert_eq!(view["battery"], in_parts(None, Some(70), None));
}

#[test]
fn an_earbud_level_that_fails_leaves_the_others_on_show() {
    let parts = with(EARBUDS, unreadable(RIGHT_BATTERY, TOLD));
    let view = ready(&parts).view();
    assert_eq!(view["battery"], in_parts(Some(60), None, Some(90)));
}
