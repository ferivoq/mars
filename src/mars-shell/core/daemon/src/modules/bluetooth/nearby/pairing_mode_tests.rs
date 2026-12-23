use serde_json::{Value, json};
use tokio::time::Instant;

use super::card::{Cards, Step};
use super::monitor::{CLOSE_DBM, Sighting};
use super::tests::read;
use crate::modules::bluetooth::products::Pictures;
use crate::modules::bluetooth::products::advert_tests::{
    AIRPODS_PAIRING, AIRPODS_STATUS, OTHER_BUD, TAGGED_BUD, airpods, bud_in_pairing_mode,
    set_up_bud, set_up_bud_heard_passively,
};
use crate::modules::bluetooth::products::tests::{catalogue, device, objects, scratch};
use crate::util::objmgr::Objects;

const ADVERT: &str = "/org/bluez/hci0/dev_A";
const TAGGED: &str = "/org/bluez/hci0/dev_B";
const STRANGER: &str = "6F:00:00:00:00:01";

fn heard_close(address: &str, mut advert: Value) -> Objects {
    advert["RSSI"] = json!(CLOSE_DBM);
    objects(&[("dev_A", device(address, &advert))])
}

fn cards_once_close(objs: &Objects) -> Cards {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.close_from_the_mirror(&read(objs), Instant::now());
    cards.offer(&read(objs));
    cards
}

fn both_buds_close() -> Objects {
    let heard_at = |rssi_dbm: i16| {
        let mut bud = bud_in_pairing_mode();
        bud["RSSI"] = json!(rssi_dbm);
        bud
    };
    objects(&[
        ("dev_A", device(OTHER_BUD, &heard_at(CLOSE_DBM + 20))),
        ("dev_B", device(TAGGED_BUD, &heard_at(CLOSE_DBM))),
    ])
}

#[test]
fn buds_in_pairing_mode_bring_the_card() {
    let mut cards = cards_once_close(&heard_close(TAGGED_BUD, bud_in_pairing_mode()));
    assert_eq!(
        cards.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
    cards.hold_for_picture(false, Instant::now());
    let shipped = scratch("buds-card");
    let state = cards.state(&catalogue(), &Pictures::at(&shipped, &shipped));
    assert_eq!(state["full_name"], "Samsung Galaxy Buds4 Pro");
    assert_eq!(state["device"], ADVERT);
}

#[test]
fn set_up_buds_bring_no_card() {
    let mut pairing_frame_from_a_random_address = bud_in_pairing_mode();
    pairing_frame_from_a_random_address["AddressType"] = json!("random");
    let not_pairing = [
        set_up_bud(),
        set_up_bud_heard_passively(),
        pairing_frame_from_a_random_address,
    ];
    for advert in not_pairing {
        let cards = cards_once_close(&heard_close(STRANGER, advert));
        assert_eq!(cards.current, None);
    }
}

#[test]
fn airpods_bring_the_card_only_in_pairing_mode() {
    let lid_open = cards_once_close(&heard_close(STRANGER, airpods(AIRPODS_STATUS)));
    assert_eq!(lid_open.current, None);
    let pairing = cards_once_close(&heard_close(STRANGER, airpods(AIRPODS_PAIRING)));
    assert_eq!(
        pairing.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
}

#[test]
fn connect_pairs_an_advert_from_a_public_address_without_waiting_for_a_twin() {
    let objs = heard_close(TAGGED_BUD, bud_in_pairing_mode());
    let mut cards = cards_once_close(&objs);
    assert_eq!(
        cards.connect(&read(&objs), Instant::now()).as_deref(),
        Some(ADVERT)
    );
    assert!(matches!(
        cards.current.as_ref().map(|card| &card.step),
        Some(Step::Pairing { .. })
    ));
}

#[test]
fn two_buds_bring_one_card_that_pairs_the_bud_the_tag_names() {
    let objs = both_buds_close();
    let mut cards = cards_once_close(&objs);
    cards.sighted(Sighting::Close(TAGGED.into()));
    assert_eq!(
        cards.connect(&read(&objs), Instant::now()).as_deref(),
        Some(TAGGED)
    );
    assert_eq!(cards.dismiss().as_deref(), Some(TAGGED));
    cards.offer(&read(&objs));
    assert_eq!(cards.current, None);
}

#[test]
fn a_card_on_any_bud_of_a_pair_pairs_the_bud_the_tag_names() {
    let mut lingering = set_up_bud();
    lingering["RSSI"] = json!(CLOSE_DBM - 30);
    for (first, last) in [("dev_A", "dev_C"), ("dev_C", "dev_A")] {
        let mut close_bud = bud_in_pairing_mode();
        close_bud["RSSI"] = json!(CLOSE_DBM + 20);
        let mut tagged_bud = bud_in_pairing_mode();
        tagged_bud["RSSI"] = json!(CLOSE_DBM);
        let objs = objects(&[
            (first, device(OTHER_BUD, &close_bud)),
            ("dev_B", device(TAGGED_BUD, &tagged_bud)),
            (last, device(STRANGER, &lingering)),
        ]);
        let mut cards = Cards::default();
        cards.sighted(Sighting::Close(format!("/org/bluez/hci0/{first}")));
        cards.offer(&read(&objs));
        assert_eq!(
            cards.connect(&read(&objs), Instant::now()).as_deref(),
            Some(TAGGED)
        );
    }
}

#[test]
fn with_the_tagged_bud_unheard_the_bud_in_pairing_mode_is_paired_over_a_lingering_one() {
    let mut pairing_bud = bud_in_pairing_mode();
    pairing_bud["RSSI"] = json!(CLOSE_DBM);
    let mut lingering = set_up_bud();
    lingering["RSSI"] = json!(CLOSE_DBM + 20);
    let objs = objects(&[
        ("dev_A", device(OTHER_BUD, &pairing_bud)),
        ("dev_B", device(STRANGER, &lingering)),
    ]);
    let mut cards = cards_once_close(&objs);
    assert_eq!(
        cards.connect(&read(&objs), Instant::now()).as_deref(),
        Some(ADVERT)
    );
}
