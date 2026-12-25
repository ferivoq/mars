use std::time::Duration;

use serde_json::json;
use tokio::time;

use super::rig::CoreEnd;
use super::rig::DEVICE;
use super::rig::LE_OBJECT;
use super::rig::OTHER_DEVICE;
use super::rig::equipped;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use super::speaker::advert;
use crate::FakeLe;

const ALMOST_A_WHOLE_SEARCH: Duration = Duration::from_secs(14);

async fn set_up_begun(core: &mut CoreEnd) {
    core.connected().await;
    core.link_became("needs_setup").await;
    assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
    core.link_became("connecting").await;
}

fn asked_of(le: &FakeLe, call: &str) -> usize {
    times(le, &format!("{call} {LE_OBJECT}"))
}

#[tokio::test(start_paused = true)]
async fn a_row_that_goes_during_the_search_cancels_the_set_up() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        set_up_begun(&mut core).await;
        until(|| le.is_discovering()).await;
        core.rows(json!([])).await;
        until(|| !le.is_discovering()).await;
        le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
        core.connected().await;
        core.link_became("needs_setup").await;
        assert_eq!(asked_of(&le, "Connect"), 0);
        assert_eq!(times(&le, "StopDiscovery"), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_row_that_drops_while_pairing_and_returns_shows_connecting_and_ends_ready() {
    let le = equipped(FakeLe::unbonded().bonding_late());
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        set_up_begun(&mut core).await;
        until(|| asked_of(&le, "Pair") == 1).await;
        core.rows(json!([])).await;
        core.topic_emptied().await;
        core.connected().await;
        core.link_became("connecting").await;
        time::sleep(Duration::from_secs(1)).await;
        assert_eq!(core.link_became("connecting").await["link"], "connecting");
        le.bond();
        assert_eq!(core.all_read().await["link"], "ready");
        assert_eq!(times(&le, "StartDiscovery"), 1);
        assert_eq!(asked_of(&le, "Disconnect"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn set_up_asked_of_a_device_bonded_meanwhile_goes_straight_to_opening() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        le.bond();
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        assert_eq!(core.all_read().await["link"], "ready");
        assert_eq!(times(&le, "StartDiscovery"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_set_ups_of_two_devices_search_one_after_the_other() {
    let le = equipped(FakeLe::unbonded());
    let product = json!({"id": "test-speaker", "extension": "test"});
    let rows = json!([
        {"id": DEVICE, "connected": true, "product": product},
        {"id": OTHER_DEVICE, "connected": true, "product": product},
    ]);
    run_while(&le, async |mut core: CoreEnd| {
        core.rows(rows).await;
        core.link_became("needs_setup").await;
        time::sleep(Duration::from_secs(1)).await;
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        let other = json!({"device": OTHER_DEVICE});
        assert_eq!(core.call("set_up", other).await, Ok(json!({"ok": true})));
        until(|| le.is_discovering()).await;
        time::sleep(ALMOST_A_WHOLE_SEARCH).await;
        assert_eq!(times(&le, "StartDiscovery"), 1);
        until(|| times(&le, "StartDiscovery") == 2).await;
        assert_eq!(times(&le, "StopDiscovery"), 1);
        until(|| times(&le, "StopDiscovery") == 2).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_extension_stopping_while_pairing_disconnects_the_le_side_it_connected() {
    let le = equipped(FakeLe::unbonded().bonding_late());
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        set_up_begun(&mut core).await;
        until(|| asked_of(&le, "Pair") == 1).await;
    })
    .await;
    assert_eq!(asked_of(&le, "Disconnect"), 1);
}

#[tokio::test(start_paused = true)]
async fn a_classic_link_already_down_before_pairing_is_not_connected_again() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        set_up_begun(&mut core).await;
        until(|| le.is_discovering()).await;
        le.lose_classic();
        le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
        until(|| asked_of(&le, "Pair") == 1).await;
        core.link_became("failed").await;
        assert_eq!(times(&le, "Connect classic"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_connect_that_fails_once_is_tried_again_at_the_same_object() {
    let le = equipped(FakeLe::unbonded().flaky_at(LE_OBJECT));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        set_up_begun(&mut core).await;
        core.all_read().await;
        assert_eq!(
            le.asked()[..5],
            [
                "StartDiscovery",
                "StopDiscovery",
                &format!("Connect {LE_OBJECT}"),
                &format!("Connect {LE_OBJECT}"),
                &format!("Pair {LE_OBJECT}"),
            ]
        );
    })
    .await;
}
