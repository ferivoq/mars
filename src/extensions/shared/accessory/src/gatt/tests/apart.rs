use serde_json::json;

use super::rig::CoreEnd;
use super::rig::LE_OBJECT;
use super::rig::equipped;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use super::speaker::advert;
use crate::FakeLe;

fn asked_of(le: &FakeLe, call: &str) -> usize {
    times(le, &format!("{call} {LE_OBJECT}"))
}

#[tokio::test(start_paused = true)]
async fn a_le_side_that_keeps_its_own_address_is_opened_there() {
    let le = equipped(FakeLe::bonded().with_le_side_apart_at(LE_OBJECT));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        assert_eq!(core.all_read().await["link"], "ready");
        assert_eq!(times(&le, "PreferredBearer bredr"), 0);
        core.rows(json!([])).await;
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn set_up_pairs_a_le_side_that_keeps_its_own_address_and_goes_on_to_ready() {
    let le = equipped(FakeLe::unbonded().with_le_side_apart_at(LE_OBJECT));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        assert_eq!(core.all_read().await["link"], "ready");
        assert_eq!(asked_of(&le, "Pair"), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_bond_that_comes_late_at_the_le_sides_own_address_is_waited_for() {
    let le = FakeLe::unbonded().bonding_late();
    let le = equipped(le.with_le_side_apart_at(LE_OBJECT));
    le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        until(|| asked_of(&le, "Pair") == 1).await;
        le.bond();
        assert_eq!(core.all_read().await["link"], "ready");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_bonded_le_side_bluez_kept_no_advert_of_is_found_again_and_not_paired_again() {
    let le = equipped(FakeLe::bonded().with_le_side_apart_at(LE_OBJECT));
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
        assert_eq!(core.verb("set_up").await, Ok(json!({"ok": true})));
        until(|| le.is_discovering()).await;
        le.advertise(LE_OBJECT, advert(FakeLe::ADDRESS));
        assert_eq!(core.all_read().await["link"], "ready");
        assert_eq!(asked_of(&le, "Pair"), 0);
    })
    .await;
}
