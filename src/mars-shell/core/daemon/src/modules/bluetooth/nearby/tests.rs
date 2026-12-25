use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::card::{Cards, Step, Then};
use super::monitor::{CLOSE_DBM, FOUND_DUE_WITHIN, Sighting};
use crate::modules::bluetooth::products::tests::{
    catalogue, device, fast_pair_advert, objects, scratch,
};
use crate::modules::bluetooth::products::{NameMatches, Pictures, Recogniser, Remembered, Twins};
use crate::modules::bluetooth::view::{self, Read};
use crate::util::objmgr::Objects;

const ADVERT: &str = "/org/bluez/hci0/dev_A";
const TWIN: &str = "/org/bluez/hci0/dev_B";

pub(super) fn read(objs: &Objects) -> Read {
    let catalogue = catalogue();
    let mut read = view::read(Some(objs));
    Recogniser {
        catalogue: &catalogue,
        remembered: &Remembered::default(),
        names: &mut NameMatches::default(),
        twins: &mut Twins::default(),
    }
    .recognise(&mut read.devices);
    read
}

fn advert_only() -> Objects {
    objects(&[(
        "dev_A",
        device("6F:00:00:00:00:01", &fast_pair_advert([0xda, 0x2d, 0xb1])),
    )])
}

fn advert_heard_at(rssi_dbm: i16, fields: &Value) -> Objects {
    let mut advert = fast_pair_advert([0xda, 0x2d, 0xb1]);
    advert["RSSI"] = json!(rssi_dbm);
    if let (Some(advert), Some(fields)) = (advert.as_object_mut(), fields.as_object()) {
        advert.extend(fields.clone());
    }
    objects(&[("dev_A", device("6F:00:00:00:00:01", &advert))])
}

fn close_advert() -> Objects {
    advert_heard_at(CLOSE_DBM, &json!({}))
}

fn with_twin(connected: bool) -> Objects {
    objects(&[
        (
            "dev_A",
            device("6F:00:00:00:00:01", &fast_pair_advert([0xda, 0x2d, 0xb1])),
        ),
        (
            "dev_B",
            device(
                "AA:00:00:00:00:02",
                &json!({"Name": "Pixel Buds Pro 2", "Connected": connected, "Paired": connected}),
            ),
        ),
    ])
}

#[test]
fn a_card_comes_only_for_a_close_pairing_advert_and_only_once() {
    let mut cards = Cards::default();
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.current, None);
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    assert_eq!(
        cards.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
    cards.dismiss();
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.current, None);
}

#[test]
fn an_offered_card_goes_when_the_device_moves_away() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    cards.sighted(Sighting::Gone(ADVERT.into()));
    assert_eq!(cards.current, None);
}

#[test]
fn connect_pairs_the_twin_and_ends_connected() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&with_twin(false)));
    assert_eq!(
        cards.connect(&read(&with_twin(false)), now).as_deref(),
        Some(TWIN)
    );
    assert_eq!(cards.follow(&read(&with_twin(true)), now), None);
    assert!(matches!(
        cards.current.as_ref().map(|c| &c.step),
        Some(Step::Connected { .. })
    ));
    assert_eq!(cards.expire(now + Duration::from_secs(5)), None);
    assert_eq!(cards.current, None);
}

#[test]
fn with_no_twin_in_time_the_advert_itself_is_paired() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.connect(&read(&advert_only()), now), None);
    assert_eq!(
        cards.expire(now + Duration::from_secs(21)),
        Some(Then::Pair(ADVERT.into()))
    );
}

#[test]
fn the_card_tells_the_product_and_its_picture() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    let shipped = scratch("card");
    let pictures = Pictures::at(&shipped, &shipped);
    cards.hold_for_picture(false, Instant::now());
    let state = cards.state(&catalogue(), &pictures);
    assert_eq!(state["on"], true);
    assert_eq!(state["step"], "offered");
    assert_eq!(state["full_name"], "Google Pixel Buds Pro 2");
    assert_eq!(state["kind"], "Earbuds");
    assert!(
        state["picture"]
            .as_str()
            .is_some_and(|p| p.ends_with("generic/earbuds.webp"))
    );
}

#[test]
fn a_card_waits_a_second_for_its_picture_and_no_longer() {
    let now = Instant::now();
    let shipped = scratch("held-card");
    let pictures = Pictures::at(&shipped, &shipped);
    let on = |cards: &Cards| cards.state(&catalogue(), &pictures)["on"] == true;
    let offered = || {
        let mut cards = Cards::default();
        cards.sighted(Sighting::Close(ADVERT.into()));
        cards.offer(&read(&advert_only()));
        cards.hold_for_picture(true, now);
        cards
    };
    let mut cards = offered();
    assert!(!on(&cards));
    assert_eq!(cards.next_expiry(), Some(now + Duration::from_secs(1)));
    cards.hold_for_picture(true, now + Duration::from_millis(900));
    assert!(!on(&cards));
    cards.hold_for_picture(true, now + Duration::from_secs(1));
    assert!(on(&cards));
    assert_eq!(cards.next_expiry(), None);
    cards.hold_for_picture(true, now + Duration::from_secs(2));
    assert!(on(&cards));

    let mut quick = offered();
    quick.hold_for_picture(false, now + Duration::from_millis(300));
    assert!(on(&quick));
}

#[test]
fn a_card_left_alone_comes_back_when_the_device_does() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    cards.sighted(Sighting::Gone(ADVERT.into()));
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    assert!(cards.current.is_some());
}

#[test]
fn not_now_while_looking_for_the_twin_stops_nothing() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.connect(&read(&advert_only()), Instant::now()), None);
    assert_eq!(cards.dismiss(), None);
    assert_eq!(cards.dismiss(), None);
}

#[test]
fn a_failed_card_comes_back_unless_closed() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    cards.pairing_failed("Couldn't connect".into(), now);
    cards.expire(now + Duration::from_mins(1));
    cards.offer(&read(&advert_only()));
    assert_eq!(
        cards.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
    cards.pairing_failed("Couldn't connect".into(), now);
    assert_eq!(cards.dismiss(), None);
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.current, None);
}

#[test]
fn a_device_forgotten_after_connecting_is_offered_again() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&with_twin(false)));
    cards.connect(&read(&with_twin(false)), now);
    cards.follow(&read(&with_twin(true)), now);
    assert!(matches!(
        cards.current.as_ref().map(|card| &card.step),
        Some(Step::Connected { .. })
    ));
    cards.expire(now + Duration::from_mins(1));
    cards.offer(&read(&with_twin(true)));
    assert_eq!(cards.current, None);
    cards.offer(&read(&with_twin(false)));
    assert_eq!(
        cards.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
}

#[test]
fn not_now_while_pairing_stops_that_pairing_only() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&with_twin(false)));
    assert_eq!(
        cards.connect(&read(&with_twin(false)), now),
        Some(TWIN.into())
    );
    assert_eq!(cards.dismiss(), Some(TWIN.into()));
}

#[test]
fn a_pairing_that_runs_out_is_stopped() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&with_twin(false)));
    cards.connect(&read(&with_twin(false)), now);
    assert_eq!(
        cards.expire(now + Duration::from_mins(2)),
        Some(Then::StopPairing(TWIN.into()))
    );
}

#[test]
fn an_offered_card_goes_with_its_advert() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    assert!(cards.current.is_some());
    cards.offer(&view::read(None));
    assert_eq!(cards.current, None);
}

#[test]
fn a_sighting_ahead_of_its_device_still_brings_the_card() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&view::read(None));
    cards.offer(&read(&advert_only()));
    assert!(cards.current.is_some());
}

#[test]
fn bluez_going_away_forgets_what_was_close() {
    let mut cards = Cards::default();
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&advert_only()));
    cards.bluez_gone();
    assert_eq!(cards.current, None);
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.current, None);
}

#[test]
fn a_close_pairing_advert_brings_the_card_with_no_sighting() {
    let mut cards = Cards::default();
    cards.close_from_the_mirror(&read(&close_advert()), Instant::now());
    cards.offer(&read(&close_advert()));
    assert_eq!(
        cards.current.as_ref().map(|card| card.step.clone()),
        Some(Step::Offered)
    );
}

#[test]
fn a_weak_pairing_advert_brings_no_card() {
    let weak = advert_heard_at(CLOSE_DBM - 1, &json!({}));
    let mut cards = Cards::default();
    cards.close_from_the_mirror(&read(&weak), Instant::now());
    cards.offer(&read(&weak));
    assert_eq!(cards.current, None);
    cards.close_from_the_mirror(&read(&advert_only()), Instant::now());
    cards.offer(&read(&advert_only()));
    assert_eq!(cards.current, None);
}

#[test]
fn a_paired_or_account_key_advert_is_not_close_by_its_rssi() {
    let now = Instant::now();
    let account_key_form = json!({"0000fe2c-0000-1000-8000-00805f9b34fb": [0, 0x40, 1, 2, 3]});
    let not_pairing = [
        advert_heard_at(CLOSE_DBM, &json!({"Paired": true})),
        advert_heard_at(CLOSE_DBM, &json!({"ServiceData": account_key_form})),
    ];
    for objs in not_pairing {
        let mut cards = Cards::default();
        assert!(cards.close_from_the_mirror(&read(&objs), now).is_empty());
        cards.offer(&read(&objs));
        assert_eq!(cards.current, None);
        let unreported = cards.close_from_the_mirror(&read(&objs), now + FOUND_DUE_WITHIN);
        assert!(unreported.is_empty());
    }
}

#[test]
fn a_close_advert_bluetoothd_never_reported_is_told_once() {
    let now = Instant::now();
    let mut cards = Cards::default();
    assert!(
        cards
            .close_from_the_mirror(&read(&close_advert()), now)
            .is_empty()
    );
    assert_eq!(
        cards.close_from_the_mirror(&read(&close_advert()), now + FOUND_DUE_WITHIN),
        [ADVERT]
    );
    let later = now + 2 * FOUND_DUE_WITHIN;
    assert!(
        cards
            .close_from_the_mirror(&read(&close_advert()), later)
            .is_empty()
    );
}

#[test]
fn a_close_advert_bluetoothd_reported_is_not_told() {
    let now = Instant::now();
    let mut reported_after = Cards::default();
    reported_after.close_from_the_mirror(&read(&close_advert()), now);
    reported_after.sighted(Sighting::Close(ADVERT.into()));
    let mut reported_before = Cards::default();
    reported_before.sighted(Sighting::Close(ADVERT.into()));
    reported_before.close_from_the_mirror(&read(&close_advert()), now);
    for mut cards in [reported_after, reported_before] {
        let unreported =
            cards.close_from_the_mirror(&read(&close_advert()), now + FOUND_DUE_WITHIN);
        assert!(unreported.is_empty());
    }
}

#[test]
fn an_unreported_advert_that_left_is_told_again_when_it_is_back() {
    let now = Instant::now();
    let back = now + 2 * FOUND_DUE_WITHIN;
    let mut cards = Cards::default();
    cards.close_from_the_mirror(&read(&close_advert()), now);
    cards.close_from_the_mirror(&read(&close_advert()), now + FOUND_DUE_WITHIN);
    cards.close_from_the_mirror(&view::read(None), back);
    cards.offer(&view::read(None));
    assert!(
        cards
            .close_from_the_mirror(&read(&close_advert()), back)
            .is_empty()
    );
    assert_eq!(
        cards.close_from_the_mirror(&read(&close_advert()), back + FOUND_DUE_WITHIN),
        [ADVERT]
    );
}

#[test]
fn an_advert_close_by_its_rssi_is_not_close_once_it_left() {
    let weak = advert_heard_at(CLOSE_DBM - 1, &json!({}));
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.close_from_the_mirror(&read(&close_advert()), now);
    cards.offer(&read(&close_advert()));
    assert!(cards.current.is_some());
    cards.close_from_the_mirror(&view::read(None), now);
    cards.offer(&view::read(None));
    assert_eq!(cards.current, None);
    cards.close_from_the_mirror(&read(&weak), now);
    cards.offer(&read(&weak));
    assert_eq!(cards.current, None);
}

#[test]
fn a_lost_device_stays_away_while_bluez_keeps_its_last_rssi() {
    let now = Instant::now();
    let mut cards = Cards::default();
    cards.close_from_the_mirror(&read(&close_advert()), now);
    cards.sighted(Sighting::Close(ADVERT.into()));
    cards.offer(&read(&close_advert()));
    assert!(cards.current.is_some());
    cards.sighted(Sighting::Gone(ADVERT.into()));
    cards.close_from_the_mirror(&read(&close_advert()), now);
    cards.offer(&read(&close_advert()));
    assert_eq!(cards.current, None);
}
