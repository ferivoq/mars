use serde_json::Value;
use serde_json::json;

use super::rig::CoreEnd;
use super::rig::DEVICE;
use super::rig::equipped;
use super::rig::row;
use super::rig::run_while;
use super::rig::times;
use super::rig::until;
use crate::FakeLe;

async fn the_row_leaves_as(rows: Value) {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        core.rows(rows).await;
        core.topic_emptied().await;
        until(|| times(&le, "Disconnect LE") == 1).await;
    })
    .await;
    assert_eq!(times(&le, "Disconnect LE"), 1);
}

#[tokio::test(start_paused = true)]
async fn a_row_turning_disconnected_lets_the_le_link_go() {
    the_row_leaves_as(row(false)).await;
}

#[tokio::test(start_paused = true)]
async fn a_row_leaving_the_topic_lets_the_le_link_go() {
    the_row_leaves_as(json!([])).await;
}

#[tokio::test(start_paused = true)]
async fn the_extension_stopping_lets_the_le_link_go() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
    })
    .await;
    assert_eq!(times(&le, "Disconnect LE"), 1);
}

#[tokio::test(start_paused = true)]
async fn no_le_disconnect_is_asked_when_the_row_leaves_with_le_down() {
    let le = equipped(FakeLe::bonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.all_read().await;
        le.lose_le(DEVICE);
        core.link_became("connecting").await;
        core.rows(json!([])).await;
        core.topic_emptied().await;
    })
    .await;
    assert_eq!(times(&le, "Disconnect LE"), 0);
}

#[tokio::test(start_paused = true)]
async fn no_le_disconnect_is_asked_when_the_extension_stops_with_le_down() {
    let le = equipped(FakeLe::unbonded());
    run_while(&le, async |mut core: CoreEnd| {
        core.connected().await;
        core.link_became("needs_setup").await;
    })
    .await;
    assert_eq!(times(&le, "Disconnect LE"), 0);
}
