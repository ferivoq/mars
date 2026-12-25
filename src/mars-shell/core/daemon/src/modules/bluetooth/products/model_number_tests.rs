use serde_json::{Value, json};

use super::model_number::ModelNumber;
use super::tests::{device, objects};
use super::*;
use crate::modules::bluetooth::view;

const INDEX: &str = r#"{
  "version": 1,
  "brands": ["Sony", "Apple"],
  "categories": ["controller", "mouse"],
  "extensions": [],
  "fields": ["id", "brand", "name", "category", "tier", "extension", "picture"],
  "products": [
    ["sony-dualsense", 0, "DualSense (PS5)", 0, 1, 0, 2],
    ["apple-magic-mouse-2", 1, "Magic Mouse 2", 1, 1, 0, 2],
    ["sony-shared-a", 0, "Shared A", 0, 1, 0, 0],
    ["sony-shared-b", 0, "Shared B", 0, 1, 0, 0],
    ["sony-pads", 0, "Pads", 0, 1, 0, 0],
    ["sony-unnamed", 0, "手柄", 0, 1, 0, 0]
  ],
  "keys": {
    "pid": {"054c:0ce6": 0, "05ac:0269": 1, "054c:0001": [2, 3]},
    "btpid": {"004c:0269": 1}
  }
}"#;

fn recognised_id(fields: &Value) -> Option<String> {
    let catalogue = Catalogue::parse(INDEX.as_bytes()).expect("the index parses");
    let objs = objects(&[("dev_A", device("AA:00:00:00:00:41", fields))]);
    let mut read = view::read(Some(&objs));
    Recogniser {
        catalogue: &catalogue,
        remembered: &Remembered::default(),
        names: &mut NameMatches::default(),
        twins: &mut Twins::default(),
    }
    .recognise(&mut read.devices);
    let product = read.devices.first()?.product?.product;
    Some(catalogue.product(product).id.clone())
}

fn with_modalias(modalias: &str) -> Value {
    json!({"Name": "Wireless Controller", "Paired": true, "Modalias": modalias})
}

#[test]
fn a_device_is_the_product_its_model_number_is_listed_for() {
    let id = |modalias| recognised_id(&with_modalias(modalias));
    assert_eq!(id("usb:v054Cp0CE6d0100").as_deref(), Some("sony-dualsense"));
    assert_eq!(
        id("bluetooth:v004Cp0269d0067").as_deref(),
        Some("apple-magic-mouse-2")
    );
    assert_eq!(
        id("usb:v05ACp0269d0067").as_deref(),
        Some("apple-magic-mouse-2")
    );
}

#[test]
fn an_unlisted_shared_or_other_registrys_number_is_no_match() {
    let id = |modalias| recognised_id(&with_modalias(modalias));
    assert_eq!(id("usb:v054CpFFFFd0100"), None);
    assert_eq!(id("usb:v054Cp0001d0100"), None);
    assert_eq!(id("bluetooth:v054Cp0CE6d0100"), None);
    assert_eq!(
        recognised_id(&json!({"Name": "Gamepad", "Paired": true})),
        None
    );
}

#[test]
fn a_malformed_modalias_has_no_number() {
    for text in [
        "",
        "usb:",
        "usb:v054C",
        "usb:v054Cp0C",
        "usb:v54Cp0CE6",
        "pci:v054Cp0CE6",
        "usb:v054Cp0Cé6",
    ] {
        assert_eq!(ModelNumber::of_modalias(text), None, "{text}");
    }
}

#[test]
fn a_name_that_goes_on_to_another_model_is_no_match() {
    let id = |name: &str| recognised_id(&json!({"Name": name, "Paired": true}));
    assert_eq!(id("Magic Mouse 2").as_deref(), Some("apple-magic-mouse-2"));
    assert_eq!(
        id("Bob's Magic Mouse 2 A1B2").as_deref(),
        Some("apple-magic-mouse-2")
    );
    for other in [
        "Magic Mouse 2 Pro",
        "Magic Mouse 2 Pro2",
        "Magic Mouse 2 FE",
        "Magic Mouse 2X",
        "Magic Mouse 25",
    ] {
        assert_eq!(id(other), None, "{other}");
    }
    assert_eq!(
        id("Magic Mouse 2 FE12").as_deref(),
        Some("apple-magic-mouse-2")
    );
}

#[test]
fn a_short_product_name_matches_only_a_whole_device_name() {
    let id = |name: &str| recognised_id(&json!({"Name": name, "Paired": true}));
    assert_eq!(id("Pads").as_deref(), Some("sony-pads"));
    assert_eq!(id("Notepads"), None);
    assert_eq!(id("耳机"), None);
}
