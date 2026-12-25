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
use super::speaker::LAMP;
use super::speaker::LEVEL;
use super::speaker::TONE;
use crate::FakeLe;

const LONG_AFTER_EVERY_RETRY: Duration = Duration::from_mins(5);
const RESOLVING_ENDS_IN_FAILURE_AFTER: Duration = Duration::from_secs(141);

#[tokio::test(start_paused = true)]
async fn a_bonded_device_is_preferred_classic_connected_over_le_subscribed_and_read() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.all_read().await;
        assert_eq!(view["link"], "ready");
        assert_eq!(
            view["present"],
            json!([[TONE, true, true, false], [LEVEL, true, false, true]])
        );
        assert_eq!(
            le.asked(),
            [
                "PreferredBearer bredr",
                "Connect LE",
                &format!("StartNotify {LEVEL}"),
                &format!("ReadValue {TONE}"),
                &format!("ReadValue {LEVEL}"),
            ]
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_already_preferring_classic_with_le_up_is_neither_switched_nor_connected() {
    let le = equipped(FakeLe::bonded().preferring_classic().with_le_up());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        assert_eq!(times(&le, "PreferredBearer bredr"), 0);
        assert_eq!(times(&le, "Connect LE"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn nothing_is_subscribed_or_read_until_the_services_are_resolved() {
    let le = equipped(FakeLe::bonded().never_resolving());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        time::sleep(Duration::from_secs(5)).await;
        assert_eq!(le.asked(), ["PreferredBearer bredr", "Connect LE"]);
        le.resolve_services();
        core.all_read().await;
        assert_eq!(times(&le, &format!("StartNotify {LEVEL}")), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_characteristic_that_indicates_is_subscribed_as_notifying() {
    let le = FakeLe::bonded()
        .with_characteristic(TONE, "read", &[1])
        .with_characteristic(LAMP, "indicate", &[0]);
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        let view = core.link_became("ready").await;
        assert_eq!(
            view["present"],
            json!([[TONE, true, false, false], [LAMP, false, false, true]])
        );
        assert_eq!(times(&le, &format!("StartNotify {LAMP}")), 1);
        assert_eq!(times(&le, &format!("StartNotify {TONE}")), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_le_connect_already_underway_still_ends_ready() {
    let le = equipped(FakeLe::bonded().connecting_le_underway());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        assert_eq!(core.all_read().await["link"], "ready");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn services_that_never_resolve_end_each_attempt_after_30_s_until_the_retries_are_spent() {
    let le = equipped(FakeLe::bonded().never_resolving());
    run_while(&le, async |mut core: CoreEnd| {
        let begun = Instant::now();
        core.connected().await;
        core.link_became("failed").await;
        let took = begun.elapsed();
        assert!(took >= RESOLVING_ENDS_IN_FAILURE_AFTER, "{took:?}");
        assert!(took < RESOLVING_ENDS_IN_FAILURE_AFTER + Duration::from_secs(1));
        assert_eq!(times(&le, "Connect LE"), 4);
        assert_eq!(times(&le, "Disconnect LE"), 4);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_whose_classic_link_is_down_is_never_connected_over_le() {
    let le = equipped(FakeLe::bonded().with_classic_down());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("failed").await;
        time::sleep(LONG_AFTER_EVERY_RETRY).await;
        assert!(le.asked().is_empty());
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_lost_le_link_is_connected_again_after_3_s() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        let lost = Instant::now();
        le.lose_le(DEVICE);
        core.link_became("connecting").await;
        time::sleep_until(lost + Duration::from_millis(2_900)).await;
        assert_eq!(times(&le, "Connect LE"), 1);
        time::sleep_until(lost + Duration::from_millis(3_100)).await;
        assert_eq!(times(&le, "Connect LE"), 2);
        core.link_became("ready").await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_lost_le_link_that_stays_away_is_retried_after_3_6_and_12_s_and_then_fails() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.refuse_le();
        let lost = Instant::now();
        le.lose_le(DEVICE);
        core.link_became("connecting").await;
        for (retry_at, connects_before) in [(3, 1), (9, 2), (21, 3)] {
            let retry_at = lost + Duration::from_secs(retry_at);
            time::sleep_until(retry_at - Duration::from_millis(100)).await;
            assert_eq!(times(&le, "Connect LE"), connects_before);
            time::sleep_until(retry_at + Duration::from_millis(100)).await;
            assert_eq!(times(&le, "Connect LE"), connects_before + 1);
        }
        core.link_became("failed").await;
        time::sleep(LONG_AFTER_EVERY_RETRY).await;
        assert_eq!(times(&le, "Connect LE"), 4);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn le_is_not_connected_until_the_sound_is_up() {
    let le = equipped(FakeLe::bonded().without_sound());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        time::sleep(Duration::from_secs(4)).await;
        assert_eq!(le.asked(), ["PreferredBearer bredr"]);
        let sound_up = Instant::now();
        le.start_sound();
        core.all_read().await;
        assert!(sound_up.elapsed() < Duration::from_secs(1));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_that_never_gets_sound_is_connected_over_le_after_6_s() {
    let le = equipped(FakeLe::bonded().without_sound());
    run_while(&le, async |mut core: CoreEnd| {
        let begun = Instant::now();
        core.connected().await;
        until(|| times(&le, "Connect LE") == 1).await;
        let took = begun.elapsed();
        assert!(took >= Duration::from_secs(6), "{took:?}");
        assert!(took < Duration::from_secs(7), "{took:?}");
        assert_eq!(core.all_read().await["link"], "ready");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_device_gone_before_its_sound_came_is_never_connected_over_le() {
    let le = equipped(FakeLe::bonded().without_sound());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "PreferredBearer bredr") == 1).await;
        core.rows(json!([])).await;
        core.topic_emptied().await;
        time::sleep(LONG_AFTER_EVERY_RETRY).await;
        assert_eq!(times(&le, "Connect LE"), 0);
        assert_eq!(times(&le, "Disconnect LE"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_classic_link_lost_while_waiting_for_sound_leaves_le_alone() {
    let le = equipped(FakeLe::bonded().without_sound());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        until(|| times(&le, "PreferredBearer bredr") == 1).await;
        le.lose_classic();
        core.link_became("failed").await;
        assert_eq!(times(&le, "Connect LE"), 0);
    })
    .await;
}
