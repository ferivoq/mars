use std::time::Duration;

use serde_json::json;
use tokio::time::Instant;

use super::rig::CoreEnd;
use super::rig::DEVICE;
use super::rig::equipped;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use super::speaker::LAMP;
use super::speaker::LEVEL;
use super::speaker::TONE;
use super::speaker::UNLISTED;
use crate::FakeLe;

#[tokio::test(start_paused = true)]
async fn only_characteristics_in_the_brands_list_are_read_written_or_subscribed() {
    let le = equipped(FakeLe::bonded())
        .with_characteristic(UNLISTED, "read write notify", &[7])
        .with_characteristic(
            "0000bb01-0000-1000-8000-00805f9b34fb",
            "read indicate",
            &[8],
        );
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        assert_eq!(core.set("tone", 2).await, Ok(json!({"ok": true})));
        let failure = core.set("stray", 1).await.expect_err("not in the list");
        assert_eq!(failure.code, "internal");
    })
    .await;
    let touched: Vec<String> = le
        .asked()
        .into_iter()
        .filter(|asked| asked.contains("0000"))
        .collect();
    assert_eq!(
        touched,
        [
            format!("StartNotify {LEVEL}"),
            format!("ReadValue {TONE}"),
            format!("ReadValue {LEVEL}"),
            format!("WriteValue {TONE} [2]"),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_uuid_under_two_services_is_used_at_the_first_path() {
    let le = FakeLe::bonded()
        .with_characteristic_at("/service0002/char0001", TONE, "read notify", &[9])
        .with_characteristic_at("/service0001/char0009", TONE, "read notify", &[1])
        .with_characteristic(LEVEL, "read", &[50]);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        assert_eq!(times(&le, &format!("StartNotify {TONE}")), 1);
        assert_eq!(times(&le, &format!("ReadValue {TONE}")), 1);
        le.notify(DEVICE, TONE, &[4]);
        core.view_where(|view| view["tone"] == 4).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_read_value_and_then_a_notification_change_the_topic() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.notify(DEVICE, LEVEL, &[60]);
        core.view_where(|view| view["level"] == 60).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_is_told_to_the_accessory_and_the_link_is_kept() {
    let le = equipped(FakeLe::bonded()).failing_reads_of(TONE);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.view_where(|view| view["level"] == 50).await;
        assert_eq!(view["unread"], json!([TONE]));
        assert_eq!(view["tone"], json!(null));
        assert_eq!(view["link"], "ready");
        assert_eq!(times(&le, "Disconnect LE"), 0);
        assert_eq!(times(&le, "Connect LE"), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_set_is_written_with_its_value() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        assert_eq!(core.set("tone", 2).await, Ok(json!({"ok": true})));
        core.view_where(|view| view["tone"] == 2).await;
        assert_eq!(le.written(), [(TONE.to_string(), vec![2])]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_refused_write_fails_the_call_and_the_link_stays_ready_for_the_next_set() {
    let le = equipped(FakeLe::bonded())
        .with_characteristic(LAMP, "write", &[0])
        .refusing_writes_to(TONE);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        let failure = core.set("tone", 2).await.expect_err("a write turned down");
        assert_eq!(failure.code, "denied");
        assert_eq!(core.set("lamp", 1).await, Ok(json!({"ok": true})));
        let view = core.link_became("ready").await;
        assert_eq!(view["tone"], 1);
        assert_eq!(le.written(), [(LAMP.to_string(), vec![1])]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn an_empty_a_forbidden_or_a_missing_write_is_never_sent() {
    let le = equipped(FakeLe::bonded()).with_characteristic(UNLISTED, "write", &[0]);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        for control in ["blank", "burn", "lamp", "stray"] {
            let failure = core.set(control, 1).await.expect_err("never sent");
            assert_eq!(failure.code, "internal", "{control}");
        }
        core.link_became("ready").await;
    })
    .await;
    assert!(le.written().is_empty());
    assert!(
        !le.asked()
            .iter()
            .any(|asked| asked.starts_with("WriteValue"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_characteristic_without_the_write_flag_is_never_written() {
    let le = FakeLe::bonded().with_characteristic(TONE, "read", &[1]);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("ready").await;
        let failure = core.set("tone", 2).await.expect_err("read only");
        assert_eq!(failure.code, "internal");
    })
    .await;
    assert!(le.written().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_read_that_gets_no_answer_holds_up_no_set_and_ends_its_round() {
    let le = equipped(FakeLe::bonded()).with_characteristic(LAMP, "write", &[0]);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.fall_silent_on(TONE);
        let shown = Instant::now();
        core.shown().await;
        until(|| times(&le, &format!("ReadValue {TONE}")) == 2).await;
        assert_eq!(core.set("lamp", 1).await, Ok(json!({"ok": true})));
        assert!(shown.elapsed() < Duration::from_secs(1));
        let view = core.view_where(|view| view["unread"] != json!([])).await;
        assert_eq!(view["link"], "ready");
        core.view_where(|view| view["unread"] == json!([TONE, LEVEL]))
            .await;
        assert!(shown.elapsed() < Duration::from_secs(6));
        assert_eq!(times(&le, &format!("ReadValue {LEVEL}")), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_write_that_gets_no_answer_is_a_timeout_and_its_value_is_read_back() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.fall_silent_on(TONE);
        let set = core.set("tone", 2);
        let failure = set.await.expect_err("a write with no answer");
        assert_eq!(failure.code, "timeout");
        until(|| times(&le, &format!("ReadValue {TONE}")) == 2).await;
    })
    .await;
}
