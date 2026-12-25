use std::time::Duration;

use serde_json::json;
use tokio::time;
use tokio::time::Instant;

use super::rig::CoreEnd;
use super::rig::DEVICE;
use super::rig::LE_OBJECT;
use super::rig::OTHER_OBJECT;
use super::rig::equipped;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use super::speaker::advert;
use crate::FakeLe;

const SEARCHES_FOR: Duration = Duration::from_secs(15);
const SOMEONE_ELSE: [u8; 6] = [0x5a, 0, 0, 0, 0, 0x09];

async fn needs_setup_then_set_up(core: &mut CoreEnd) {
    core.connected().await;
    core.link_became("needs_setup").await;
    assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
    core.link_became("connecting").await;
}

#[tokio::test(start_paused = true)]
async fn an_unbonded_device_needs_setup_and_nothing_else_is_asked_of_bluez_even_on_retry() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        time::sleep(Duration::from_mins(1)).await;
        assert!(le.asked().is_empty());
        assert_eq!(core.verb("retry").await, Ok(json!({"ok": true})));
        time::sleep(Duration::from_mins(1)).await;
        core.link_became("needs_setup").await;
        assert!(le.asked().is_empty());
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn set_up_finds_the_accessory_pairs_its_le_side_and_goes_on_to_ready() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        until(|| le.is_discovering()).await;
        le.advertise(OTHER_OBJECT, advert(SOMEONE_ELSE));
        le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
        core.all_read().await;
        core.link_became("ready").await;
        assert!(!le.is_discovering());
        let asked = le.asked();
        assert_eq!(
            asked[..6],
            [
                "StartDiscovery",
                "StopDiscovery",
                &format!("Connect {LE_OBJECT}"),
                &format!("Pair {LE_OBJECT}"),
                "PreferredBearer bredr",
                "Connect LE",
            ]
        );
        assert_eq!(times(&le, "PreferredBearer bredr"), 1);
        assert_eq!(times(&le, "Connect classic"), 0);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_search_that_finds_no_match_stops_after_15_s_touching_nothing_and_fails() {
    let le = equipped(FakeLe::unbonded());
    le.advertise(OTHER_OBJECT, advert(SOMEONE_ELSE));
    run_while(&le, async |mut core: CoreEnd| {
        let begun = Instant::now();
        needs_setup_then_set_up(&mut core).await;
        core.link_became("failed").await;
        assert!(begun.elapsed() >= SEARCHES_FOR);
        assert!(!le.is_discovering());
        assert_eq!(le.asked(), ["StartDiscovery", "StopDiscovery"]);
        assert_eq!(core.verb("retry").await, Ok(json!({"ok": true})));
        core.link_became("needs_setup").await;
        assert_eq!(le.asked(), ["StartDiscovery", "StopDiscovery"]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_search_that_cannot_start_is_still_stopped_and_fails() {
    let le = equipped(FakeLe::unbonded().failing_discovery());
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        core.link_became("failed").await;
        assert_eq!(le.asked(), ["StartDiscovery", "StopDiscovery"]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_pairing_that_fails_leaves_no_search_running_and_fails() {
    let le = equipped(FakeLe::unbonded().failing_pair());
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        core.link_became("failed").await;
        assert!(!le.is_discovering());
        assert_eq!(
            le.asked(),
            [
                "StartDiscovery",
                "StopDiscovery",
                &format!("Connect {LE_OBJECT}"),
                &format!("Pair {LE_OBJECT}"),
                &format!("Disconnect {LE_OBJECT}"),
            ]
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn an_address_the_accessory_left_is_passed_over_for_the_one_it_has_now() {
    let le = equipped(FakeLe::unbonded().unreachable_at(OTHER_OBJECT));
    le.advertise(OTHER_OBJECT, advert(FakeLe::ADDRESS));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        core.all_read().await;
        core.link_became("ready").await;
        assert!(!le.is_discovering());
        assert_eq!(
            le.asked()[..9],
            [
                "StartDiscovery",
                "StopDiscovery",
                &format!("Connect {OTHER_OBJECT}"),
                &format!("Connect {OTHER_OBJECT}"),
                &format!("Disconnect {OTHER_OBJECT}"),
                "StartDiscovery",
                "StopDiscovery",
                &format!("Connect {LE_OBJECT}"),
                &format!("Pair {LE_OBJECT}"),
            ]
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_extension_stopping_mid_search_stops_the_search() {
    let le = equipped(FakeLe::unbonded());
    let begun = Instant::now();
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        until(|| le.is_discovering()).await;
    })
    .await;
    assert!(begun.elapsed() < SEARCHES_FOR);
    assert!(!le.is_discovering());
    assert_eq!(le.asked(), ["StartDiscovery", "StopDiscovery"]);
}

#[tokio::test(start_paused = true)]
async fn a_classic_link_that_drops_during_set_up_is_connected_again_once() {
    let le = equipped(FakeLe::unbonded().dropping_classic_on_pair());
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        core.all_read().await;
        assert_eq!(times(&le, "Connect classic"), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_second_set_up_while_one_runs_starts_no_second_search() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        until(|| le.is_discovering()).await;
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        core.link_became("failed").await;
        assert_eq!(times(&le, "StartDiscovery"), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_le_side_that_is_the_classic_device_itself_never_has_its_classic_link_cut() {
    let le = equipped(FakeLe::unbonded().failing_pair());
    le.advertise(DEVICE, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        needs_setup_then_set_up(&mut core).await;
        core.link_became("failed").await;
        assert_eq!(times(&le, &format!("Pair {DEVICE}")), 1);
        assert_eq!(times(&le, &format!("Disconnect {DEVICE}")), 0);
    })
    .await;
}
