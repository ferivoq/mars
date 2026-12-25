use std::path::Path;

use serde_json::{Value, json};

use super::tests::{device, objects};
use super::*;
use crate::modules::bluetooth::dressing;
use crate::modules::bluetooth::view::{self, Shown};

const INDEX: &str = r#"{
  "version": 1,
  "brands": ["Sony", "Samsung", "Anker Soundcore"],
  "categories": ["earbuds", "headphones", "controller"],
  "extensions": ["sony-headphones", "galaxy-buds", "soundcore"],
  "fields": ["id", "brand", "name", "category", "tier", "extension", "picture"],
  "products": [
    ["sony-wh-1000xm5", 0, "WH-1000XM5", 1, 1, 1, 0],
    ["samsung-galaxy-buds4-pro", 1, "Galaxy Buds4 Pro", 0, 1, 0, 0],
    ["samsung-level-on", 1, "Level On", 1, 1, 0, 0]
  ],
  "services": [
    ["96CC203E-5068-46AD-B32D-E316F5E069BA", 0, 0, [0, 1]],
    ["2e73a4ad-332d-41fc-90e2-16bef06523f2", 1, 1, [0]],
    ["0cf12d31-fac3-4553-bd80-d6832e7", 2, 2, [1, 2]]
  ],
  "keys": {}
}"#;

const SONY_V1: &str = "96cc203e-5068-46ad-b32d-E316F5E069BA";
const GALAXY_BUDS: &str = "2e73a4ad-332d-41fc-90e2-16bef06523f2";
const SOUNDCORE_LIBERTY: &str = "0cf12d31-fac3-4553-bd80-d6832e7c1a2b";
const ADDRESS: &str = "AA:00:00:00:00:21";

fn catalogue() -> Catalogue {
    Catalogue::parse(INDEX.as_bytes()).expect("the service index parses")
}

fn shown_for(fields: &Value, remembered_as: Option<&str>) -> Option<Shown> {
    let catalogue = catalogue();
    let mut remembered = Remembered::default();
    if let Some(id) = remembered_as {
        remembered.remember(ADDRESS, id);
    }
    let objs = objects(&[("dev_A", device(ADDRESS, fields))]);
    let mut read = view::read(Some(&objs));
    Recogniser {
        catalogue: &catalogue,
        remembered: &remembered,
        names: &mut NameMatches::default(),
        twins: &mut Twins::default(),
    }
    .recognise(&mut read.devices);
    let pictures = Pictures::at(Path::new("shipped"), Path::new("cache"));
    let device = read.devices.iter().find(|d| d.path.ends_with("dev_A"))?;
    Some(dressing::shown(&catalogue, &pictures, device))
}

fn paired_with(uuids: &[&str]) -> Value {
    json!({"Name": "Buds", "Paired": true, "Icon": "audio-headphones", "UUIDs": uuids})
}

#[test]
fn a_paired_device_with_a_listed_service_gets_its_extension_and_no_made_up_model() {
    let shown = shown_for(&paired_with(&[SONY_V1]), None).expect("recognised by its service");
    assert_eq!(shown.id, None);
    assert_eq!(shown.brand, "Sony");
    assert_eq!(shown.full_name, "Buds");
    assert_eq!(shown.kind, Some("Earbuds"));
    assert!(shown.picture.ends_with("generic/earbuds.webp"));
    assert_eq!(shown.extension.as_deref(), Some("sony-headphones"));
}

#[test]
fn of_a_services_categories_the_one_its_icon_fits_gives_the_kind_and_shape() {
    let shown = shown_for(&paired_with(&[SOUNDCORE_LIBERTY]), None).expect("recognised");
    assert_eq!(shown.kind, Some("Headphones"));
    assert!(shown.picture.ends_with("generic/headphones.webp"));
    let fields = json!({"Name": "Pad", "Paired": true, "Icon": "input-gaming", "UUIDs": [SOUNDCORE_LIBERTY]});
    let shown = shown_for(&fields, None).expect("recognised");
    assert!(shown.picture.ends_with("generic/controller.webp"));
}

#[test]
fn service_uuids_match_whatever_their_case() {
    let upper = SONY_V1.to_ascii_uppercase();
    let shown = shown_for(&paired_with(&[upper.as_str()]), None).expect("recognised");
    assert_eq!(shown.extension.as_deref(), Some("sony-headphones"));
}

#[test]
fn a_listed_start_of_a_uuid_matches_every_model_behind_it() {
    let shown = shown_for(&paired_with(&[SOUNDCORE_LIBERTY]), None).expect("recognised");
    assert_eq!(shown.brand, "Anker Soundcore");
    assert_eq!(shown.extension.as_deref(), Some("soundcore"));
    let shorter = shown_for(&paired_with(&["0cf12d31-fac3"]), None).expect("shown by its kind");
    assert_eq!(shorter.extension, None);
}

#[test]
fn a_single_category_gives_the_kind_and_shape() {
    let shown = shown_for(&paired_with(&[GALAXY_BUDS]), None).expect("recognised");
    assert_eq!(shown.kind, Some("Earbuds"));
    assert!(shown.picture.ends_with("generic/earbuds.webp"));
}

#[test]
fn a_matched_product_wins_over_a_service() {
    let shown =
        shown_for(&paired_with(&[SOUNDCORE_LIBERTY]), Some("sony-wh-1000xm5")).expect("known");
    assert_eq!(shown.id.as_deref(), Some("sony-wh-1000xm5"));
    assert_eq!(shown.full_name, "Sony WH-1000XM5");
    assert_eq!(shown.extension.as_deref(), Some("sony-headphones"));
}

#[test]
fn a_matched_product_never_takes_another_brands_extension() {
    let shown = shown_for(
        &paired_with(&[SOUNDCORE_LIBERTY]),
        Some("samsung-galaxy-buds4-pro"),
    )
    .expect("known");
    assert_eq!(shown.brand, "Samsung");
    assert_eq!(shown.extension, None);
}

#[test]
fn a_matched_product_without_an_extension_takes_its_services_extension() {
    let fields = paired_with(&[GALAXY_BUDS]);
    let shown = shown_for(&fields, Some("samsung-galaxy-buds4-pro")).expect("known");
    assert_eq!(shown.id.as_deref(), Some("samsung-galaxy-buds4-pro"));
    assert_eq!(shown.extension.as_deref(), Some("galaxy-buds"));
    let without = shown_for(&paired_with(&[]), Some("samsung-galaxy-buds4-pro")).expect("known");
    assert_eq!(without.extension, None);
}

#[test]
fn a_matched_product_never_takes_an_extension_built_for_another_kind() {
    let shown = shown_for(&paired_with(&[GALAXY_BUDS]), Some("samsung-level-on")).expect("known");
    assert_eq!(shown.id.as_deref(), Some("samsung-level-on"));
    assert_eq!(shown.extension, None);
}

#[test]
fn an_unpaired_device_is_never_recognised_by_its_services() {
    let fields = json!({"Name": "Buds", "UUIDs": [SONY_V1]});
    let shown = shown_for(&fields, None).expect("shown by its kind");
    assert_eq!(shown.extension, None);
    assert_eq!(shown.brand, "");
}

#[test]
fn a_service_that_is_not_a_uuid_is_refused() {
    for bad in [
        "",
        "-",
        "--",
        "0cf12d31_fac3",
        "0cf12d31-fac3-4553-bd80-d6832e7c1a2b0",
    ] {
        let index = INDEX.replace("0cf12d31-fac3-4553-bd80-d6832e7", bad);
        assert!(Catalogue::parse(index.as_bytes()).is_err(), "{bad:?}");
    }
}

#[test]
fn a_device_with_no_product_or_service_is_shown_by_its_kind() {
    let headset = json!({"Name": "Acme 700", "Paired": true, "Class": 0x24_0404});
    let shown = shown_for(&headset, None).expect("shown by its kind");
    assert_eq!(shown.kind, Some("Audio Device"));
    assert!(shown.picture.ends_with("generic/audio.webp"));
    let nothing_known = shown_for(&json!({"Name": "Acme", "Paired": true}), None).expect("shown");
    assert_eq!(nothing_known.kind, None);
    assert!(nothing_known.picture.ends_with("generic/other.webp"));
}
