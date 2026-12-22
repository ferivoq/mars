use super::*;

#[tokio::test(start_paused = true)]
async fn a_small_speaker_is_read_and_set_through_core() {
    let le = equipped(FakeLe::bonded(), SMALL_SPEAKER);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.link_became("ready").await;
        assert_eq!(view["tone"]["chosen"], "marshall");
        assert_eq!(view["battery"]["single"], 80);
        assert_eq!(reads(&le), [OLD_TONE, OLD_STACK, BATTERY, FIRMWARE, MODEL]);
        assert_eq!(times(&le, &format!("StartNotify {OLD_STACK}")), 1);

        core.set("tone", &json!("push")).await.expect("a tone set");
        assert_eq!(le.written(), [(OLD_TONE.to_string(), vec![2])]);
        core.view_where(|view| view["tone"]["chosen"] == "push")
            .await;
        until(|| times(&le, &format!("ReadValue {OLD_TONE}")) == 2).await;

        core.set("stack", &json!(true)).await.expect("a stack set");
        assert_eq!(le.written()[1], (OLD_STACK.to_string(), vec![1]));
        core.view_where(|view| view["switches"]["stack"] == true)
            .await;
        assert_eq!(times(&le, &format!("ReadValue {OLD_STACK}")), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_stack_mode_that_fails_to_start_reaches_the_topic_as_a_refusal() {
    let le = equipped(FakeLe::bonded(), SMALL_SPEAKER);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("ready").await;
        core.set("stack", &json!(true)).await.expect("a stack set");
        le.notify(DEVICE, OLD_STACK, &[3]);
        let view = core.view_where(|view| view.get("refused").is_some()).await;
        let refused = json!({"control": "stack", "message": "Stack mode didn't start"});
        assert_eq!(view["refused"], refused);
        assert_eq!(view["switches"]["stack"], false);
        assert_eq!(view["link"], "ready");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_write_the_device_turns_down_fails_the_call_and_keeps_the_link() {
    let le = equipped(FakeLe::bonded(), SMALL_SPEAKER).refusing_writes_to(OLD_TONE);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("ready").await;
        let refused = core.set("tone", &json!("push")).await;
        assert_eq!(refused.expect_err("a refusal").code, "denied");
        core.set("stack", &json!(true)).await.expect("a stack set");
        let view = core
            .view_where(|view| view["switches"]["stack"] == true)
            .await;
        assert_eq!(view["link"], "ready");
        assert_eq!(view["tone"]["chosen"], "marshall");
        assert_eq!(le.written(), [(OLD_STACK.to_string(), vec![1])]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_read_that_fails_and_parts_no_control_needs_leave_the_rest_of_the_page() {
    let parts = with(HEADPHONES, unreadable(NEW_TOUCH_LOCK, PUSHED));
    let parts = with(&parts, part(NEW_EQUALIZER, PUSHED, SLOTS_ON_JAZZ));
    let parts = with(&parts, part(OLD_TONE, READ, &[1]));
    let le = equipped(FakeLe::bonded(), &parts);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.link_became("ready").await;
        assert_eq!(view["noise"]["chosen"], "anc");
        assert_eq!(view["eq"]["chosen"], "jazz");
        assert_eq!(view["switches"], json!({}));
        let read = reads(&le);
        assert!(read.iter().any(|uuid| uuid == NEW_TOUCH_LOCK));
        assert!(
            !read
                .iter()
                .any(|uuid| uuid == NEW_CUSTOM_EQ || uuid == OLD_TONE)
        );

        core.set("eq", &json!("custom"))
            .await
            .expect("a preset set");
        assert_eq!(le.written(), [(NEW_EQUALIZER.to_string(), vec![1, 2, 1])]);
        let view = core.view_where(|view| !view["eq_bands"].is_null()).await;
        assert_eq!(view["eq_bands"][2]["value"], 6);
        assert_eq!(times(&le, &format!("ReadValue {NEW_CUSTOM_EQ}")), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn showing_the_page_reads_again_only_what_the_speaker_does_not_push() {
    let le = equipped(FakeLe::bonded(), SMALL_SPEAKER);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("ready").await;
        core.shows(&[PAGE]).await;
        until(|| times(&le, &format!("ReadValue {BATTERY}")) == 2).await;
        assert_eq!(times(&le, &format!("ReadValue {OLD_TONE}")), 2);
        assert_eq!(times(&le, &format!("ReadValue {OLD_STACK}")), 1);
        core.shows(&[]).await;
        core.shows(&[PAGE]).await;
        until(|| times(&le, &format!("ReadValue {BATTERY}")) == 3).await;
        assert_eq!(times(&le, &format!("ReadValue {OLD_STACK}")), 1);
        assert_eq!(times(&le, &format!("ReadValue {MODEL}")), 1);
        assert!(le.written().is_empty());
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_speaker_that_gives_no_control_is_tried_again_and_then_cannot_be_reached() {
    let parts = with(SMALL_SPEAKER, unreadable(OLD_TONE, SET));
    let parts = with(&parts, unreadable(OLD_STACK, PUSHED));
    let le = equipped(FakeLe::bonded(), &parts);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.link_became("failed").await;
        assert_eq!(view["tone"], Value::Null);
        assert!(times(&le, &format!("ReadValue {OLD_TONE}")) > 1);
        assert!(le.written().is_empty());
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_speaker_whose_controls_are_of_no_use_is_unsupported() {
    let parts = [part(NEW_TWO_BAND, PUSHED, &[4, 5, 5, 5, 6])];
    let le = equipped(FakeLe::bonded(), &parts);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("unsupported").await;
        assert_eq!(reads(&le), [NEW_TWO_BAND]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_with_no_control_is_unsupported_and_nothing_of_it_is_read() {
    let parts = [part(BATTERY, READ, &[80]), part(FIRMWARE, READ, b"1.2.3")];
    let le = equipped(FakeLe::bonded(), &parts);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("unsupported").await;
        assert!(reads(&le).is_empty());
        assert!(le.written().is_empty());
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_speaker_with_no_le_bond_is_set_up_through_the_advert_that_names_its_address() {
    let le = equipped(FakeLe::unbonded(), SMALL_SPEAKER);
    let mut other = FakeLe::ADDRESS;
    other[5] ^= 0xff;
    le.advertise(OTHER_OBJECT, advert(other));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        assert!(reads(&le).is_empty());
        let args = json!({"device": DEVICE});
        core.call("set_up", args).await.expect("a set-up begun");
        let view = core.link_became("ready").await;
        assert_eq!(view["tone"]["chosen"], "marshall");
        assert_eq!(times(&le, &format!("Pair {LE_OBJECT}")), 1);
        assert_eq!(times(&le, &format!("Pair {OTHER_OBJECT}")), 0);
    })
    .await;
}
