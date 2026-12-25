use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use super::*;

struct Dmi(PathBuf);

impl Dmi {
    fn new(test: &str, fields: &[(&str, &str)]) -> Dmi {
        let root = env::temp_dir().join(format!("about-machine-{test}-{}", process::id()));
        let folder = root.join(DMI);
        fs::create_dir_all(&folder).unwrap();
        for (name, value) in fields {
            fs::write(folder.join(name), format!("{value}\n")).unwrap();
        }
        Dmi(root)
    }
}

impl Drop for Dmi {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn shown(test: &str, fields: &[(&str, &str)]) -> Option<(String, bool)> {
    let dmi = Dmi::new(test, fields);
    Machine::read(&dmi.0).map(|machine| (machine.name, machine.is_board))
}

#[test]
fn a_laptop_shows_the_more_descriptive_of_its_two_names() {
    for (test, family, name, expected) in [
        ("family", "Aurora Book 14", "AB14X", "Aurora Book 14"),
        ("name", "Aurora", "Aurora 13 9310", "Aurora 13 9310"),
        ("no-family", "", "940XHA", "940XHA"),
    ] {
        let fields = [
            ("chassis_type", "10"),
            ("product_family", family),
            ("product_name", name),
            ("board_name", "0X1Y2Z"),
        ];
        assert_eq!(shown(test, &fields), Some((expected.to_string(), false)));
    }
}

#[test]
fn a_home_built_desktop_is_named_by_its_motherboard() {
    for (test, product, board, expected) in [
        (
            "code",
            "MS-7E26",
            "B650 GAMING PLUS WIFI (MS-7E26)",
            "B650 GAMING PLUS WIFI",
        ),
        (
            "filler",
            "System Product Name",
            "ROG STRIX B550-F GAMING",
            "ROG STRIX B550-F GAMING",
        ),
        (
            "same",
            "B650 AORUS ELITE AX",
            "B650 AORUS ELITE AX",
            "B650 AORUS ELITE AX",
        ),
        (
            "oem",
            "To Be Filled By O.E.M.",
            "X570 Taichi",
            "X570 Taichi",
        ),
    ] {
        let fields = [
            ("chassis_type", "3"),
            ("product_name", product),
            ("board_name", board),
        ];
        assert_eq!(shown(test, &fields), Some((expected.to_string(), true)));
    }
}

#[test]
fn a_bought_desktop_whose_names_are_all_codes_is_not_a_motherboard() {
    for (test, product, board) in [
        ("two-codes", "iMac19,1", "Mac-AA95B1DDAB278B95"),
        ("one-code", "NUC11PAHi5", "NUC11PAHi5"),
        ("short", "SER8", "AHWSA1"),
    ] {
        let fields = [
            ("chassis_type", "3"),
            ("product_name", product),
            ("board_name", board),
        ];
        assert_eq!(shown(test, &fields), Some((product.to_string(), false)));
    }
}

#[test]
fn a_bought_desktop_keeps_its_own_name() {
    let fields = [
        ("chassis_type", "3"),
        ("product_name", "OptiPlex 7090"),
        ("board_name", "0J37VM"),
    ];
    assert_eq!(
        shown("bought", &fields),
        Some(("OptiPlex 7090".to_string(), false))
    );
}

#[test]
fn a_machine_that_says_nothing_has_no_name() {
    assert_eq!(
        shown("nothing", &[("product_name", "Default string")]),
        None
    );
}

#[test]
fn only_a_code_in_brackets_is_dropped_from_a_board() {
    assert_eq!(without_code("PRO Z790-A WIFI (MS-7E07)"), "PRO Z790-A WIFI");
    assert_eq!(
        without_code("Example Board (rev B)"),
        "Example Board (rev B)"
    );
    assert_eq!(without_code("(MS-7E07)"), "(MS-7E07)");
}

#[test]
fn a_chassis_tells_a_laptop_from_a_desktop() {
    assert!(is_laptop(&Dmi::new("laptop", &[("chassis_type", "10")]).0));
    assert!(!is_laptop(&Dmi::new("desktop", &[("chassis_type", "3")]).0));
    assert!(!is_laptop(&Dmi::new("no-chassis", &[]).0));
}

#[test]
fn firmware_shows_its_whole_version_and_the_month_it_is_from() {
    let dmi = Dmi::new(
        "firmware",
        &[
            ("bios_version", "P07ABC.330.250516.01"),
            ("bios_date", "05/16/2025"),
        ],
    );
    assert_eq!(
        Firmware::read(&dmi.0),
        Some(Firmware {
            version: "P07ABC.330.250516.01".to_string(),
            month: Some("2025-05".to_string()),
        })
    );
    for date in ["13/01/2025", "2025-05-16", "01/01/0000", ""] {
        assert_eq!(month_of(date), None, "{date}");
    }
}
