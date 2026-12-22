use serde_json::{Value, json};

use super::advert::{Advert, Scheme};
use super::recognition::Source;
use super::remembered::Remembered;
use super::tests::{catalogue, device, objects, product_of, recognised};
use crate::modules::bluetooth::view;

pub(crate) const TAGGED_BUD: &str = "AA:BB:CC:DD:DE:DB";
pub(crate) const OTHER_BUD: &str = "AA:BB:CC:DD:11:22";
pub(crate) const AIRPODS_PAIRING: u8 = 0x00;
pub(crate) const AIRPODS_STATUS: u8 = 0x01;
const BUDS_SERVICE: &str = "a7a473e9-19c6-491b-aea6-7ea92b8f043a";
const BUDS_NAME: &str = "Alice's Buds";
const BUDS4_PRO_BLACK: u32 = 0x0167;
const AIRPODS_PRO: u32 = 0x200e;
const STRANGER: &str = "6F:00:00:00:00:01";

fn buds_pairing_frame() -> Vec<u8> {
    let mut frame = vec![0x02, 0x09, 0x01, 0x00, 0x00, 0x00, 0x15, 0x06];
    frame.resize(27, 0x00);
    frame.extend([0x03, 0x01, 0x67, 0x01]);
    frame.extend(b"[Headphone] ");
    frame
}

fn buds_status_frame() -> Vec<u8> {
    let mut frame = vec![
        0x42, 0x09, 0x81, 0x02, 0x14, 0x15, 0x06, 0x21, 0x01, 0x08, 0x5a, 0xa5, 0x01, 0x67, 0x05,
    ];
    frame.resize(24, 0x00);
    frame
}

fn buds_battery_block() -> Vec<u8> {
    vec![
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 90, 80, 85, 0x00, 0x03, 0x14,
    ]
}

pub(crate) fn bud_in_pairing_mode() -> Value {
    json!({
        "Name": BUDS_NAME,
        "ManufacturerData": {"117": buds_pairing_frame()},
        "ServiceData": {BUDS_SERVICE: [0x01, 0x67, 0xdb, 0xde, 0x09]},
    })
}

pub(crate) fn set_up_bud() -> Value {
    json!({
        "ManufacturerData": {"117": buds_battery_block()},
        "ServiceData": {BUDS_SERVICE: [0x01, 0x67, 0xdb, 0xde, 0x0f]},
        "AddressType": "random",
    })
}

pub(crate) fn set_up_bud_heard_passively() -> Value {
    let mut bud = set_up_bud();
    bud["ManufacturerData"]["117"] = json!(buds_status_frame());
    bud
}

pub(crate) fn airpods_frame(prefix: u8) -> Vec<u8> {
    let lid_open_both_in_case = [0x64, 0xaa, 0x3a, 0x01, 0x00, 0x00];
    let mut frame = vec![0x07, 0x19, prefix, 0x0e, 0x20];
    frame.extend(lid_open_both_in_case);
    frame.resize(27, 0x5a);
    frame
}

pub(crate) fn airpods(prefix: u8) -> Value {
    apple_advert(&airpods_frame(prefix))
}

fn apple_advert(records: &[u8]) -> Value {
    json!({"ManufacturerData": {"76": records}, "AddressType": "random"})
}

fn samsung_frame_alone(frame: &[u8]) -> Value {
    json!({"ManufacturerData": {"117": frame}})
}

fn advert_from(address: &str, fields: &Value) -> Option<Advert> {
    let objs = objects(&[("dev_A", device(address, fields))]);
    view::read(Some(&objs)).devices[0].advert
}

fn heard_at(rssi_dbm: i64, mut advert: Value) -> Value {
    advert["RSSI"] = json!(rssi_dbm);
    advert
}

#[test]
fn the_buds_pairing_frame_means_pairing_mode_only_from_a_public_address() {
    let advert = advert_from(TAGGED_BUD, &bud_in_pairing_mode()).expect("decoded");
    assert_eq!(advert.key, Scheme::Samsung.key(BUDS4_PRO_BLACK));
    assert!(advert.pairing_mode);
    assert!(
        advert
            .pair
            .is_some_and(|tag| tag.ends(TAGGED_BUD) && !tag.ends(OTHER_BUD))
    );
    let mut from_a_random_address = bud_in_pairing_mode();
    from_a_random_address["AddressType"] = json!("random");
    let advert = advert_from(STRANGER, &from_a_random_address).expect("decoded");
    assert_eq!(advert.key, Scheme::Samsung.key(BUDS4_PRO_BLACK));
    assert!(!advert.pairing_mode);
}

#[test]
fn the_buds_model_is_read_from_whichever_part_of_the_advert_arrived() {
    let model = |pairing_mode| Advert {
        key: Scheme::Samsung.key(BUDS4_PRO_BLACK),
        pairing_mode,
        pair: None,
    };
    let pairing_frame = samsung_frame_alone(&buds_pairing_frame());
    assert_eq!(advert_from(TAGGED_BUD, &pairing_frame), Some(model(true)));
    let status_frame = samsung_frame_alone(&buds_status_frame());
    assert_eq!(advert_from(STRANGER, &status_frame), Some(model(false)));
    let battery_block = samsung_frame_alone(&buds_battery_block());
    assert_eq!(advert_from(STRANGER, &battery_block), None);
    let set_up = advert_from(STRANGER, &set_up_bud()).expect("decoded");
    assert_eq!(set_up.key, Scheme::Samsung.key(BUDS4_PRO_BLACK));
    assert!(!set_up.pairing_mode && set_up.pair.is_some());
}

#[test]
fn airpods_are_in_pairing_mode_only_under_the_pairing_prefix() {
    let model = |pairing_mode| Advert {
        key: Scheme::Apple.key(AIRPODS_PRO),
        pairing_mode,
        pair: None,
    };
    assert_eq!(
        advert_from(STRANGER, &airpods(AIRPODS_PAIRING)),
        Some(model(true))
    );
    assert_eq!(
        advert_from(STRANGER, &airpods(AIRPODS_STATUS)),
        Some(model(false))
    );
    let not_a_status_frame = 0x07;
    assert_eq!(advert_from(STRANGER, &airpods(not_a_status_frame)), None);
}

#[test]
fn a_proximity_record_is_read_behind_other_records_and_only_at_its_genuine_length() {
    let nearby_info_first = [vec![0x10, 0x02, 0x1b, 0x00], airpods_frame(AIRPODS_STATUS)].concat();
    let behind = advert_from(STRANGER, &apple_advert(&nearby_info_first)).expect("decoded");
    assert_eq!(behind.key, Scheme::Apple.key(AIRPODS_PRO));
    let pairing_behind = [vec![0x10, 0x02, 0x1b, 0x00], airpods_frame(AIRPODS_PAIRING)].concat();
    let unwatched = advert_from(STRANGER, &apple_advert(&pairing_behind)).expect("decoded");
    assert!(!unwatched.pairing_mode);
    let mut clone = airpods_frame(AIRPODS_STATUS);
    clone[1] = 0x13;
    clone.truncate(2 + 0x13);
    assert_eq!(advert_from(STRANGER, &apple_advert(&clone)), None);
    let mut cut_short = airpods_frame(AIRPODS_STATUS);
    cut_short.truncate(20);
    assert_eq!(advert_from(STRANGER, &apple_advert(&cut_short)), None);
}

#[test]
fn each_scheme_finds_its_own_products_by_key() {
    let catalogue = catalogue();
    let id = |scheme: Scheme, number: u32| {
        catalogue
            .by_key(scheme.key(number))
            .map(|at| catalogue.product(at).id.clone())
    };
    assert_eq!(
        id(Scheme::FastPair, 0x00da_2db1).as_deref(),
        Some("google-pixel-buds-pro-2")
    );
    assert_eq!(
        id(Scheme::Samsung, BUDS4_PRO_BLACK).as_deref(),
        Some("samsung-galaxy-buds4-pro")
    );
    assert_eq!(
        id(Scheme::Samsung, 0x0168).as_deref(),
        Some("samsung-galaxy-buds4-pro")
    );
    assert_eq!(
        id(Scheme::Apple, AIRPODS_PRO).as_deref(),
        Some("apple-airpods-pro-1st-gen")
    );
    assert_eq!(id(Scheme::Apple, BUDS4_PRO_BLACK), None);
    assert_eq!(id(Scheme::FastPair, AIRPODS_PRO), None);
}

#[test]
fn samsung_keys_that_are_not_sixteen_bit_are_skipped() {
    let catalogue = catalogue();
    for other_width in [0x0001_1716, 0x02] {
        assert_eq!(catalogue.by_key(Scheme::Samsung.key(other_width)), None);
    }
}

#[test]
fn two_buds_of_one_pair_are_one_row_at_the_address_the_tag_names() {
    let objs = objects(&[
        (
            "dev_A",
            device(OTHER_BUD, &heard_at(-40, bud_in_pairing_mode())),
        ),
        (
            "dev_B",
            device(TAGGED_BUD, &heard_at(-70, bud_in_pairing_mode())),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (other, _) = product_of(&read, "dev_A").expect("recognised");
    let (kept, id) = product_of(&read, "dev_B").expect("recognised");
    assert_eq!(id, "samsung-galaxy-buds4-pro");
    assert_eq!(
        kept.product.map(|p| p.source),
        Some(Source::Advert(Scheme::Samsung))
    );
    assert!(kept.listed_when_found() && !other.listed_when_found());
    assert_eq!(other.pairs_through.as_deref(), Some(kept.path.as_str()));
    assert_eq!(kept.name, BUDS_NAME);
}

#[test]
fn with_no_address_the_tag_names_the_stronger_bud_is_kept() {
    let objs = objects(&[
        (
            "dev_A",
            device("AA:BB:CC:DD:33:44", &heard_at(-70, bud_in_pairing_mode())),
        ),
        (
            "dev_B",
            device(OTHER_BUD, &heard_at(-40, bud_in_pairing_mode())),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (weaker, _) = product_of(&read, "dev_A").expect("recognised");
    let (stronger, _) = product_of(&read, "dev_B").expect("recognised");
    assert!(stronger.listed_when_found() && !weaker.listed_when_found());
}

#[test]
fn buds_of_different_pairs_each_keep_their_row() {
    let mut another_pair = bud_in_pairing_mode();
    another_pair["ServiceData"][BUDS_SERVICE] = json!([0x01, 0x67, 0x44, 0x33, 0x09]);
    let objs = objects(&[
        ("dev_A", device(TAGGED_BUD, &bud_in_pairing_mode())),
        ("dev_B", device("AA:BB:CC:DD:33:44", &another_pair)),
    ]);
    let read = recognised(&objs, &Remembered::default());
    assert!(read.devices.iter().all(view::Dev::listed_when_found));
    assert!(read.devices.iter().all(|bud| bud.pairs_through.is_none()));
}

#[test]
fn a_pairing_advert_from_a_public_address_takes_no_twin() {
    let objs = objects(&[
        ("dev_A", device(TAGGED_BUD, &bud_in_pairing_mode())),
        (
            "dev_B",
            device("AA:00:00:00:00:02", &json!({"Name": "Galaxy Buds4 Pro"})),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (bud, _) = product_of(&read, "dev_A").expect("recognised");
    assert!(bud.listed_when_found());
    let (same_model, _) = product_of(&read, "dev_B").expect("named");
    assert_eq!(same_model.twin_of, None);
    assert_eq!(same_model.product.map(|p| p.source), Some(Source::Name));
}

#[test]
fn airpods_in_pairing_mode_step_aside_for_their_classic_twin() {
    let objs = objects(&[
        ("dev_A", device(STRANGER, &airpods(AIRPODS_PAIRING))),
        (
            "dev_B",
            device(
                "AA:00:00:00:00:02",
                &json!({"Name": "AirPods Pro (1st gen)"}),
            ),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (advert, _) = product_of(&read, "dev_A").expect("recognised");
    assert!(advert.hidden);
    let (twin, id) = product_of(&read, "dev_B").expect("recognised");
    assert_eq!(id, "apple-airpods-pro-1st-gen");
    assert_eq!(twin.twin_of.as_deref(), Some(advert.path.as_str()));
}

#[test]
fn an_unnamed_advert_is_listed_under_its_product_name_only_in_pairing_mode() {
    let objs = objects(&[
        ("dev_A", device(STRANGER, &airpods(AIRPODS_PAIRING))),
        (
            "dev_B",
            device("6F:00:00:00:00:02", &airpods(AIRPODS_STATUS)),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (pairing, id) = product_of(&read, "dev_A").expect("recognised");
    assert_eq!(id, "apple-airpods-pro-1st-gen");
    assert_eq!(pairing.name, "AirPods Pro (1st gen)");
    assert!(pairing.listed_when_found());
    let (in_use, id) = product_of(&read, "dev_B").expect("recognised");
    assert_eq!(id, "apple-airpods-pro-1st-gen");
    assert!(!in_use.hidden && !in_use.listed_when_found());
}

#[test]
fn set_up_buds_that_send_a_name_are_listed_as_their_product() {
    let mut named = set_up_bud();
    named["Name"] = json!("Bob's Buds");
    let objs = objects(&[("dev_A", device(STRANGER, &named))]);
    let read = recognised(&objs, &Remembered::default());
    let (bud, id) = product_of(&read, "dev_A").expect("recognised");
    assert_eq!(id, "samsung-galaxy-buds4-pro");
    assert_eq!(bud.name, "Bob's Buds");
    assert!(bud.listed_when_found());
}

#[test]
fn the_other_buds_advert_is_hidden_once_the_pair_is_paired_here() {
    let mut remembered = Remembered::default();
    remembered.remember(TAGGED_BUD, "samsung-galaxy-buds4-pro");
    let mut other_bud = set_up_bud();
    other_bud["Name"] = json!(BUDS_NAME);
    let objs = objects(&[
        (
            "dev_A",
            device(TAGGED_BUD, &json!({"Name": BUDS_NAME, "Paired": true})),
        ),
        ("dev_B", device(STRANGER, &other_bud)),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (unowned, _) = product_of(&read, "dev_B").expect("recognised");
    assert!(unowned.listed_when_found());
    let read = recognised(&objs, &remembered);
    let (owned, _) = product_of(&read, "dev_B").expect("recognised");
    assert!(!owned.listed_when_found());
}

#[test]
fn a_fast_pair_model_nobody_lists_leaves_the_buds_key_to_name_the_product() {
    let mut bud = bud_in_pairing_mode();
    bud["ServiceData"]["0000fe2c-0000-1000-8000-00805f9b34fb"] = json!([0x0f, 0x0f, 0x0f]);
    let objs = objects(&[("dev_A", device(TAGGED_BUD, &bud))]);
    let read = recognised(&objs, &Remembered::default());
    let (bud, id) = product_of(&read, "dev_A").expect("recognised");
    assert_eq!(id, "samsung-galaxy-buds4-pro");
    assert_eq!(
        bud.advert.map(|advert| advert.key.scheme),
        Some(Scheme::Samsung)
    );
}

#[test]
fn paired_buds_are_known_by_the_model_their_service_names_whatever_they_are_called() {
    let paired = json!({
        "Name": "Alice's Buds",
        "Paired": true,
        "UUIDs": ["0000110b-0000-1000-8000-00805f9b34fb", "d908aab5-7a90-4cbe-8641-86a553db0167"],
    });
    let objs = objects(&[("dev_A", device(TAGGED_BUD, &paired))]);
    let read = recognised(&objs, &Remembered::default());
    let (buds, id) = product_of(&read, "dev_A").expect("recognised");
    assert_eq!(id, "samsung-galaxy-buds4-pro");
    assert_eq!(buds.name, "Alice's Buds");
}
