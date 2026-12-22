use super::*;

#[test]
fn nothing_is_asked_before_the_characteristics_are_known() {
    let accessory = Marshall::of_product("");
    assert_eq!(accessory.view()["link"], "connecting");
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn each_part_a_control_needs_is_read_once() {
    let mut accessory = present(SMALL_SPEAKER);
    assert_eq!(
        owed(&accessory),
        [OLD_TONE, OLD_STACK, BATTERY, FIRMWARE, MODEL]
    );
    for request in accessory.to_ask() {
        accessory.sent(request);
    }
    assert!(accessory.to_ask().is_empty());
    assert_eq!(accessory.view()["link"], "connecting");
}

#[test]
fn the_link_is_ready_once_every_read_was_answered() {
    let mut accessory = present(SMALL_SPEAKER);
    for request in accessory.to_ask() {
        accessory.sent(request);
    }
    for part in &SMALL_SPEAKER[..4] {
        hear(&mut accessory, part.uuid, part.value.unwrap());
        assert_eq!(accessory.view()["link"], "connecting");
    }
    hear(&mut accessory, MODEL, b"Small speaker");
    assert_eq!(accessory.view()["link"], "ready");
}

#[test]
fn a_read_that_fails_takes_its_control_away_and_never_the_page() {
    let parts = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    let mut accessory = present(&parts);
    let read = answer(&mut accessory, &parts);
    assert_eq!(read.len(), 5);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["tone"], Value::Null);
    assert_eq!(view["switches"], json!({"stack": false}));
    assert!(accessory.to_ask().is_empty());
    assert_eq!(
        set(&accessory, "tone", &json!("push")),
        Err(Refused::NotReported("tone"))
    );
}

#[test]
fn the_new_family_is_read_and_the_old_one_left_alone() {
    let mut accessory = present(HOME_SPEAKER);
    let read = answer(&mut accessory, HOME_SPEAKER);
    assert_eq!(
        read,
        [NEW_TWO_BAND, NEW_PLACEMENT, NEW_NIGHT_MODE, FIRMWARE]
    );
    assert_eq!(accessory.view()["placement"]["chosen"], "back_wall");
}

#[test]
fn the_new_family_wins_even_when_only_the_old_one_could_be_set() {
    let parts = [part(NEW_TONE, READ, &[2]), part(OLD_TONE, SET, &[1])];
    let parts = with(&parts, part(OLD_STACK, PUSHED, &[0]));
    let mut accessory = present(&parts);
    assert_eq!(answer(&mut accessory, &parts), [OLD_STACK]);
    assert_eq!(accessory.view()["tone"], Value::Null);
    assert_eq!(
        set(&accessory, "tone", &json!("push")),
        Err(Refused::NotOnThisModel("tone"))
    );
}

#[test]
fn a_part_that_cannot_be_both_read_and_written_is_never_touched() {
    let parts = [
        part(OLD_TONE, "w", &[1]),
        part(NEW_PLACEMENT, READ, &[1]),
        part(NEW_NIGHT_MODE, "wn", &[1]),
        part(OLD_STACK, PUSHED, &[1]),
    ];
    let mut accessory = present(&parts);
    assert_eq!(answer(&mut accessory, &parts), [OLD_STACK]);
    let view = accessory.view();
    assert_eq!(view["tone"], Value::Null);
    assert_eq!(view["placement"], Value::Null);
    assert_eq!(view["switches"], json!({"stack": true}));
}

#[test]
fn a_part_whose_control_is_missing_is_never_read() {
    let parts = [
        part(NEW_TRANSPARENCY, SET, &[30]),
        part(NEW_CANCELLING, SET, &[70]),
        part(NEW_CUSTOM_EQ, SET, &[5, 5, 5, 5, 5]),
        part(NEW_TOUCH_LOCK, PUSHED, &[0]),
    ];
    let mut accessory = present(&parts);
    assert_eq!(answer(&mut accessory, &parts), [NEW_TOUCH_LOCK]);
    let view = accessory.view();
    assert_eq!(view["anc_level"], Value::Null);
    assert_eq!(view["eq_bands"], Value::Null);
}

#[test]
fn a_device_with_no_control_is_unsupported_and_nothing_of_it_is_read() {
    let parts = [
        part(BATTERY, READ, &[80]),
        part(FIRMWARE, READ, b"1.2.3"),
        part(NEW_CANCELLING, SET, &[70]),
        part(OLD_TONE, READ, &[1]),
    ];
    let accessory = present(&parts);
    assert_eq!(accessory.view()["link"], "unsupported");
    assert!(accessory.to_ask().is_empty());
    assert_eq!(
        set(&accessory, "tone", &json!("push")),
        Err(Refused::UnsupportedModel)
    );
    let nothing = present(&[]);
    assert_eq!(nothing.view()["link"], "unsupported");
}

#[test]
fn the_custom_bands_are_read_only_once_the_preset_is_custom() {
    let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, SLOTS_ON_JAZZ));
    let mut accessory = present(&parts);
    let read = answer(&mut accessory, &parts);
    assert!(!read.contains(&NEW_CUSTOM_EQ));
    assert_eq!(accessory.view()["link"], "ready");
    assert_eq!(accessory.view()["eq_bands"], Value::Null);
    hear(&mut accessory, NEW_EQUALIZER, SLOTS_ON_CUSTOM);
    assert_eq!(owed(&accessory), [NEW_CUSTOM_EQ]);
    assert_eq!(answer(&mut accessory, &parts), [NEW_CUSTOM_EQ]);
    assert_eq!(accessory.view()["eq_bands"][4]["value"], 8);
}

#[test]
fn the_link_waits_for_the_custom_bands_when_the_preset_is_custom_from_the_start() {
    let mut accessory = present(HEADPHONES);
    let first = answer_once(&mut accessory, HEADPHONES);
    assert_eq!(first.len(), 7);
    assert!(!first.contains(&NEW_CUSTOM_EQ));
    assert_eq!(accessory.view()["link"], "connecting");
    assert_eq!(answer(&mut accessory, HEADPHONES), [NEW_CUSTOM_EQ]);
    assert_eq!(accessory.view()["link"], "ready");
}

#[test]
fn a_value_pushed_before_its_read_counts_as_the_answer() {
    let mut accessory = present(SMALL_SPEAKER);
    hear(&mut accessory, OLD_STACK, &[1]);
    assert_eq!(owed(&accessory), [OLD_TONE, BATTERY, FIRMWARE, MODEL]);
    answer(&mut accessory, SMALL_SPEAKER);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["switches"], json!({"stack": true}));
}

#[test]
fn when_no_control_could_be_read_the_link_is_lost_and_tried_again() {
    let parts = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    let parts = with(&parts, unreadable(OLD_STACK, PUSHED));
    let mut accessory = present(&parts);
    assert_eq!(answer(&mut accessory, &parts).len(), 5);
    assert!(matches!(
        accessory.link(),
        Link::Waiting {
            retries_made: 0,
            ..
        }
    ));
    let view = accessory.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["battery"], battery(None));
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn the_last_retry_that_reads_no_control_ends_as_failed_for_try_again() {
    let parts = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    let parts = with(&parts, unreadable(OLD_STACK, PUSHED));
    let mut accessory = Marshall::of_product("");
    accessory.set_link(Link::Trying { retries_made: 3 });
    let found = parts.iter().map(found).collect();
    accessory.received(&Heard::Present(found));
    answer(&mut accessory, &parts);
    assert_eq!(accessory.link(), Link::Failed);
    assert_eq!(accessory.view()["link"], "failed");
}

#[test]
fn the_link_is_not_judged_before_the_last_read_was_answered() {
    let parts = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    let mut accessory = present(&parts);
    for request in accessory.to_ask() {
        accessory.sent(request);
    }
    fail(&mut accessory, OLD_TONE);
    assert_eq!(accessory.link(), Link::Trying { retries_made: 0 });
    for uuid in [BATTERY, FIRMWARE, MODEL] {
        fail(&mut accessory, uuid);
    }
    assert_eq!(accessory.link(), Link::Trying { retries_made: 0 });
    hear(&mut accessory, OLD_STACK, &[1]);
    assert_eq!(accessory.link(), Link::Ready);
}

#[test]
fn controls_that_answer_with_nothing_of_use_make_the_device_unsupported() {
    let five_real_bands = part(NEW_TWO_BAND, PUSHED, &[4, 5, 5, 5, 6]);
    let parts = [five_real_bands, part(FIRMWARE, READ, b"7.0")];
    let mut accessory = present(&parts);
    answer(&mut accessory, &parts);
    assert_eq!(accessory.view()["link"], "unsupported");
    assert_eq!(
        set(&accessory, "bass", &json!(3)),
        Err(Refused::UnsupportedModel)
    );
}

#[test]
fn a_control_that_failed_beside_one_of_no_use_is_tried_again() {
    let five_real_bands = part(NEW_TWO_BAND, PUSHED, &[4, 5, 5, 5, 6]);
    let parts = [five_real_bands, unreadable(OLD_TONE, SET)];
    let mut accessory = present(&parts);
    answer(&mut accessory, &parts);
    assert!(matches!(accessory.link(), Link::Waiting { .. }));
}

#[test]
fn a_ready_link_stays_ready_when_a_later_value_is_of_no_use() {
    let parts = [part(OLD_TONE, SET, &[1])];
    let mut accessory = ready(&parts);
    hear(&mut accessory, OLD_TONE, &[1, 1]);
    let view = accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["tone"], Value::Null);
}

#[test]
fn a_lost_link_forgets_what_was_heard_and_reads_again_on_the_next() {
    let mut accessory = ready(SMALL_SPEAKER);
    accessory.forget_the_link();
    accessory.set_link(Link::Trying { retries_made: 1 });
    let view = accessory.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["battery"]["single"], Value::Null);
    assert_eq!(view["switches"], json!({}));
    assert!(accessory.to_ask().is_empty());
    let found = SMALL_SPEAKER.iter().map(found).collect();
    accessory.received(&Heard::Present(found));
    assert_eq!(owed(&accessory).len(), 5);
}

#[test]
fn a_set_before_the_link_is_ready_is_refused() {
    let accessory = present(SMALL_SPEAKER);
    assert_eq!(
        set(&accessory, "tone", &json!("push")),
        Err(Refused::NotReady)
    );
}

#[test]
fn a_value_for_a_uuid_nobody_listed_changes_nothing() {
    let mut accessory = ready(SMALL_SPEAKER);
    let before = accessory.view();
    hear(&mut accessory, "0000aa10-0000-1000-8000-00805f9b34fb", &[1]);
    fail(&mut accessory, "0000aa10-0000-1000-8000-00805f9b34fb");
    assert_eq!(accessory.view(), before);
}
