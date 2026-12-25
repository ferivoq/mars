use std::cell::Cell;
use std::time::Duration;

use serde_json::json;
use tokio::time;
use tokio::time::Instant;

use super::rig::CoreEnd;
use super::rig::DEVICE;
use super::rig::equipped;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use super::speaker::LEVEL;
use super::speaker::NOT_A_SPEAKER;
use super::speaker::TONE;
use crate::FakeLe;

const LONG_AFTER_THE_OPEN_ENDED: Duration = Duration::from_mins(5);
const CORE_WAITS_FOR_A_STOP: Duration = Duration::from_secs(2);

fn late() -> FakeLe {
    equipped(FakeLe::bonded().resolved_by_classic()).withholding_characteristics()
}

#[tokio::test(start_paused = true)]
async fn a_le_connect_underway_is_asked_again_until_le_is_up_and_nothing_is_followed_before() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 3).await;
        assert_eq!(times(&le, &format!("StartNotify {LEVEL}")), 0);
        le.release_le();
        assert_eq!(core.all_read().await["link"], "ready");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn services_resolved_by_classic_open_nothing_until_the_characteristics_are_exported() {
    let le = late();
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        time::sleep(Duration::from_secs(5)).await;
        assert_eq!(core.link_became("connecting").await["present"], json!([]));
        le.export(DEVICE, 2);
        let view = core.all_read().await;
        assert_eq!(
            view["present"],
            json!([[TONE, true, true, false], [LEVEL, true, false, true]])
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn characteristics_exported_in_parts_are_all_present() {
    let le = late();
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        le.export(DEVICE, 1);
        time::sleep(Duration::from_millis(200)).await;
        le.export(DEVICE, 1);
        let present = core.all_read().await["present"].clone();
        assert_eq!(present.as_array().map(Vec::len), Some(2));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_that_exports_nothing_named_is_present_with_none_after_the_full_wait() {
    let le = late();
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        time::sleep(LONG_AFTER_THE_OPEN_ENDED).await;
        assert_eq!(core.link_became("connecting").await["present"], json!([]));
        assert_eq!(times(&le, "Connect LE"), 1);
        assert_eq!(times(&le, "Disconnect LE"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn le_up_just_before_the_deadline_is_no_verdict_and_the_retry_reads_everything() {
    let le = late().holding_le_down();
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        time::sleep(Duration::from_millis(29_500)).await;
        le.release_le();
        time::sleep(Duration::from_secs(3)).await;
        le.export(DEVICE, 2);
        core.all_read().await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn le_that_comes_up_after_the_row_went_is_let_go_then() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        core.rows(json!([])).await;
        time::sleep(Duration::from_secs(20)).await;
        assert_eq!(times(&le, "Disconnect LE"), 0);
        le.release_le();
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn le_that_comes_up_after_the_last_attempt_failed_is_let_go_then() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("failed").await;
        assert_eq!(times(&le, "Disconnect LE"), 0);
        time::sleep(Duration::from_secs(5)).await;
        le.release_le();
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_row_back_while_le_is_still_coming_up_takes_that_link_over() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        core.rows(json!([])).await;
        core.topic_emptied().await;
        core.connected().await;
        until(|| times(&le, "Connect LE") == 2).await;
        le.release_le();
        core.all_read().await;
        assert_eq!(times(&le, "Disconnect LE"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_row_that_flickers_while_le_is_coming_up_still_has_it_let_go() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        core.rows(json!([])).await;
        core.connected().await;
        core.rows(json!([])).await;
        time::sleep(Duration::from_secs(1)).await;
        le.release_le();
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn le_that_comes_up_while_the_extension_stops_is_let_go() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    let coming = le.clone();
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        tokio::spawn(async move {
            time::sleep(Duration::from_millis(300)).await;
            coming.release_le();
        });
    })
    .await;
    assert_eq!(times(&le, "Disconnect LE"), 1);
}

#[tokio::test(start_paused = true)]
async fn the_extension_stopping_with_le_never_coming_up_leaves_in_time() {
    let le = equipped(FakeLe::bonded().holding_le_down());
    let stopping = Cell::new(None);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        stopping.set(Some(Instant::now()));
    })
    .await;
    let stopping = stopping.get().expect("a script that ran");
    assert!(stopping.elapsed() < CORE_WAITS_FOR_A_STOP);
    assert_eq!(times(&le, "Disconnect LE"), 0);
}

#[tokio::test(start_paused = true)]
async fn a_slow_le_disconnect_holds_up_no_topic_and_the_next_open_waits_for_it() {
    let takes = Duration::from_secs(2);
    let le = equipped(FakeLe::bonded().disconnecting_le_in(takes));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        let gone = Instant::now();
        core.rows(json!([])).await;
        core.topic_emptied().await;
        assert!(gone.elapsed() < takes, "{:?}", gone.elapsed());
        core.connected().await;
        until(|| times(&le, "Connect LE") == 2).await;
        assert!(gone.elapsed() >= takes, "{:?}", gone.elapsed());
        assert_eq!(times(&le, "Disconnect LE"), 1);
        core.all_read().await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_extension_stopping_asks_a_slow_le_disconnect_and_leaves_in_time() {
    let le = equipped(FakeLe::bonded().disconnecting_le_in(Duration::from_mins(1)));
    let stopping = Cell::new(None);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        stopping.set(Some(Instant::now()));
    })
    .await;
    let stopping = stopping.get().expect("a script that ran");
    assert!(stopping.elapsed() < CORE_WAITS_FOR_A_STOP);
    assert_eq!(times(&le, "Disconnect LE"), 1);
}

#[tokio::test(start_paused = true)]
async fn a_start_notify_that_fails_keeps_the_link_and_reports_no_notify() {
    let le = equipped(FakeLe::bonded().failing_notify_of(LEVEL));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.all_read().await;
        assert_eq!(view["link"], "ready");
        assert_eq!(
            view["present"],
            json!([[TONE, true, true, false], [LEVEL, true, false, false]])
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_page_that_gets_shown_has_the_accessory_read_again() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        assert_eq!(times(&le, &format!("ReadValue {TONE}")), 1);
        core.shown().await;
        until(|| times(&le, &format!("ReadValue {TONE}")) == 2).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn an_accessory_found_unsupported_on_its_link_has_the_link_closed_and_le_let_go() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.notify(DEVICE, LEVEL, &[NOT_A_SPEAKER]);
        core.link_became("unsupported").await;
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
}
