use super::*;

const NEW_FAMILY_TAIL: &str = "-1337-1dea-feed-c0ffee70c0de";
const BLUETOOTH_TAIL: &str = "-0000-1000-8000-00805f9b34fb";

fn short(uuid: &str) -> &str {
    &uuid[4..8]
}

#[test]
fn every_used_uuid_belongs_to_one_characteristic_and_no_other_uuid_does() {
    let listed = Characteristic::ALL.iter();
    let listed: Vec<&str> = listed.flat_map(|one| one.uuids().iter().copied()).collect();
    assert_eq!(listed, USED);
    for (at, uuid) in USED.iter().enumerate() {
        assert!(!USED[..at].contains(uuid), "{uuid} is listed twice");
    }
    assert_eq!(
        Characteristic::by_uuid("0000aa10-0000-1000-8000-00805f9b34fb"),
        None
    );
}

#[test]
fn the_new_family_comes_before_the_old_one() {
    let written = Characteristic::ALL.into_iter();
    for characteristic in written.filter(|characteristic| characteristic.is_written()) {
        let uuids = characteristic.uuids();
        assert!(uuids[0].ends_with(NEW_FAMILY_TAIL), "{characteristic:?}");
        if let Some(old) = uuids.get(1) {
            assert!(old.ends_with(BLUETOOTH_TAIL), "{characteristic:?}");
            assert!(old.starts_with("0000aa"), "{characteristic:?}");
        }
        assert!(uuids.len() <= 2, "{characteristic:?}");
    }
}

#[test]
fn battery_and_about_have_one_uuid_each_and_only_the_earbud_levels_are_the_vendors() {
    let read_only = Characteristic::ALL.into_iter();
    for characteristic in read_only.filter(|characteristic| !characteristic.is_written()) {
        let uuids = characteristic.uuids();
        assert_eq!(uuids.len(), 1);
        let standard = uuids[0].starts_with("00002a") && uuids[0].ends_with(BLUETOOTH_TAIL);
        let of_a_part = Characteristic::BATTERY_PARTS.contains(&characteristic);
        assert_eq!(standard, !of_a_part, "{characteristic:?}");
    }
}

#[test]
fn the_earbud_levels_are_right_left_and_case_in_that_order() {
    let parts = [
        (Characteristic::RightBattery, "0001"),
        (Characteristic::LeftBattery, "0002"),
        (Characteristic::CaseBattery, "0003"),
    ];
    for (part, end) in parts {
        let uuid = format!("7a573e5d-9330-4d9b-8660-63c33fc5{end}");
        assert_eq!(part.uuids(), [uuid.as_str()]);
    }
}

#[test]
fn each_characteristic_has_the_numbers_of_the_vendor_table() {
    let numbers = [
        (Characteristic::Tone, "0025", Some("aa33")),
        (Characteristic::Stack, "001c", Some("aa2a")),
        (Characteristic::Noise, "0013", Some("aa20")),
        (Characteristic::Transparency, "0019", Some("aa27")),
        (Characteristic::Cancelling, "001a", Some("aa28")),
        (Characteristic::TwoBand, "000f", Some("aa16")),
        (Characteristic::Equalizer, "0017", Some("aa25")),
        (Characteristic::CustomEq, "0018", Some("aa26")),
        (Characteristic::Placement, "001e", Some("aa2c")),
        (Characteristic::NightMode, "001f", Some("aa2d")),
        (Characteristic::TouchLock, "0014", Some("aa21")),
        (Characteristic::Preservation, "002f", None),
        (Characteristic::Battery, "2a19", None),
        (Characteristic::Firmware, "2a26", None),
        (Characteristic::Model, "2a24", None),
    ];
    let parts = Characteristic::BATTERY_PARTS.len();
    assert_eq!(numbers.len() + parts, Characteristic::COUNT);
    for (characteristic, first, second) in numbers {
        let uuids = characteristic.uuids();
        assert_eq!(short(uuids[0]), first);
        assert_eq!(uuids.get(1).map(|uuid| short(uuid)), second);
    }
}

#[test]
fn a_uuid_is_found_whatever_its_case() {
    let upper = "0000AA33-0000-1000-8000-00805F9B34FB";
    assert_eq!(Characteristic::by_uuid(upper), Some(Characteristic::Tone));
    let new = "00000025-1337-1DEA-FEED-C0FFEE70C0DE";
    assert_eq!(Characteristic::by_uuid(new), Some(Characteristic::Tone));
}

#[test]
fn the_index_follows_the_order_of_all() {
    for (at, characteristic) in Characteristic::ALL.into_iter().enumerate() {
        assert_eq!(characteristic.index(), at);
    }
}

#[test]
fn battery_and_about_are_read_only() {
    for characteristic in Characteristic::ALL {
        let about = [Characteristic::Firmware, Characteristic::Model];
        let read_only = characteristic == Characteristic::Battery
            || Characteristic::BATTERY_PARTS.contains(&characteristic)
            || about.contains(&characteristic);
        assert_eq!(characteristic.is_written(), !read_only);
    }
}
