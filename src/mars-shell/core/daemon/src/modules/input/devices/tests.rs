use std::path::PathBuf;
use std::{env, process};

use super::*;

const LETTERS_AND_NUMBER_PAD: &str =
    "KEY=1500f02000403 ff803078f870d001 febfffdffbcfffff fffffffffffffffe";
const LETTERS_ONLY: &str = "KEY=10000 0 0 1007fff ffffff7ffffffffe";

const BUILT_IN: &str = r#"I: Bus=0011 Vendor=0001 Product=0001 Version=ab83
N: Name="AT Translated Set 2 keyboard"
P: Phys=isa0060/serio0/input0
U: Uniq=
H: Handlers=sysrq kbd leds event2 rfkill
B: PROP=0
B: KEY=1500f02000403 ff803078f870d001 febfffdffbcfffff fffffffffffffffe

"#;
const TOUCHPAD_AND_ITS_MOUSE: &str = r#"I: Bus=0018 Vendor=14e5 Product=650e Version=0100
N: Name="ZNT0001:00 14E5:650E Mouse"
P: Phys=i2c-ZNT0001:00
U: Uniq=
H: Handlers=mouse0 event7
B: PROP=0
B: KEY=30000 0 0 0 0
B: REL=3

I: Bus=0018 Vendor=14e5 Product=650e Version=0100
N: Name="ZNT0001:00 14E5:650E Touchpad"
P: Phys=i2c-ZNT0001:00
U: Uniq=
H: Handlers=mouse1 event8
B: PROP=5
B: KEY=e520 10000 0 0 0 0
B: ABS=2e0800000000003

"#;
const TOUCHSCREEN: &str = r#"I: Bus=0018 Vendor=27c6 Product=0123 Version=0100
N: Name="GXTP7936:00 27C6:0123"
P: Phys=i2c-GXTP7936:00
H: Handlers=mouse2 event9
B: PROP=2
B: KEY=400 0 0 0 0 0
B: ABS=260800000000003

"#;
const POWER_BUTTON: &str = r#"I: Bus=0019 Vendor=0000 Product=0001 Version=0000
N: Name="Power Button"
P: Phys=PNP0C0C/button/input0
H: Handlers=kbd event1
B: PROP=0
B: KEY=8000 10000000000000 0

"#;

fn root(case: &str, list: &str) -> PathBuf {
    let root = env::temp_dir().join(format!("mars-input-devices-{}-{case}", process::id()));
    fs::remove_dir_all(&root).ok();
    fs::create_dir_all(root.join("proc/bus/input")).unwrap();
    fs::write(root.join(DEVICE_LIST), list).unwrap();
    root
}

fn attached(case: &str, list: &str) -> Attached {
    Attached::in_root(&root(case, list)).unwrap()
}

fn usb(name: &str, event: &str, keys: &str) -> String {
    format!(
        "I: Bus=0003 Vendor=046d Product=408a Version=0111\nN: Name=\"{name}\"\n\
         P: Phys=usb-0000:00:14.0-1/{event}\nU: Uniq=\nH: Handlers=kbd {event}\n\
         B: PROP=0\nB: {keys}\n\n"
    )
}

fn mouse(bus: &str, properties: &str) -> String {
    format!(
        "I: Bus={bus} Vendor=0002 Product=0001 Version=0000\nN: Name=\"Acme Mouse\"\n\
         P: Phys=somewhere/input0\nU: Uniq=\nH: Handlers=mouse3 event20\n\
         B: PROP={properties}\nB: KEY=70000 0 0 0 0\nB: REL=903\n\n"
    )
}

#[test]
fn a_laptop_alone_has_a_touchpad_and_no_mouse_or_keyboard_of_its_own_to_name() {
    let list = [POWER_BUTTON, BUILT_IN, TOUCHPAD_AND_ITS_MOUSE, TOUCHSCREEN].concat();
    let laptop = attached("laptop", &list);
    assert_eq!(laptop.touchpads, ["znt0001:00-14e5:650e-touchpad"]);
    assert!(laptop.clickpad);
    assert!(!laptop.mouse);
    assert_eq!(laptop.keyboards.len(), 1);
    assert!(!laptop.keyboards[0].external);
    assert!(!laptop.number_pad_claimed());
    assert!(laptop.is_built_in("at-translated-set-2-keyboard"));
    assert!(!laptop.is_built_in("power-button"));
}

#[test]
fn a_mouse_counts_unless_it_is_a_program_or_an_empty_ps2_port_beside_a_touchpad() {
    let beside_a_pad = |case: &str, bus: &str, properties: &str| {
        attached(
            case,
            &[TOUCHPAD_AND_ITS_MOUSE, &mouse(bus, properties)].concat(),
        )
        .mouse
    };
    assert!(beside_a_pad("usb", "0003", "0"));
    assert!(!beside_a_pad("program", "0006", "0"));
    assert!(!beside_a_pad("port", "0011", "1"));
    assert!(beside_a_pad("stick", "0011", "21"));
    assert!(attached("desktop", &mouse("0011", "0")).mouse);
}

#[test]
fn the_parts_of_one_keyboard_are_one_and_share_its_shortest_name() {
    let list = [
        usb("Acme K8", "event30", LETTERS_ONLY),
        usb("Acme K8 Keyboard", "event31", LETTERS_AND_NUMBER_PAD),
        usb("Acme K8 System Control", "event32", "KEY=1"),
    ]
    .concat();
    let desk = attached("parts", &list);
    assert_eq!(desk.keyboards.len(), 1);
    let keyboard = &desk.keyboards[0];
    assert_eq!(keyboard.name, "Acme K8");
    assert_eq!(keyboard.hyprland_names, ["acme-k8", "acme-k8-keyboard"]);
    assert!(keyboard.external);
    assert!(desk.number_pad_claimed());
    assert!(!attached("tenkeyless", &usb("Acme", "event30", LETTERS_ONLY)).number_pad_claimed());
}

#[test]
fn a_usb_keyboard_inside_the_laptop_is_the_built_in_one() {
    let root = root(
        "inside",
        &usb("Acme N-Key", "event4", LETTERS_AND_NUMBER_PAD),
    );
    fs::create_dir_all(root.join("sys/class/input/event4")).unwrap();
    fs::write(root.join("sys/class/input/event4/dev"), "13:68\n").unwrap();
    fs::create_dir_all(root.join(UDEV_RECORDS)).unwrap();
    fs::write(
        root.join(UDEV_RECORDS).join("c13:68"),
        "E:ID_INPUT=1\nE:ID_INTEGRATION=internal\n",
    )
    .unwrap();
    let laptop = Attached::in_root(&root).unwrap();
    assert!(!laptop.keyboards[0].external);
    assert!(!laptop.number_pad_claimed());
}

#[test]
fn a_space_at_the_end_of_a_name_stays_in_hyprlands_name_only() {
    let desk = attached("space", &usb("Acme KB ", "event30", LETTERS_ONLY));
    assert_eq!(desk.keyboards[0].name, "Acme KB");
    assert_eq!(desk.keyboards[0].hyprland_names, ["acme-kb-"]);
}

#[test]
fn hyprlands_number_after_a_shared_name_is_the_same_keyboard() {
    let desk = attached("numbered", &usb("Acme", "event30", LETTERS_ONLY));
    let keyboard = &desk.keyboards[0];
    assert!(keyboard.is("acme"));
    assert!(keyboard.is("acme-2"));
    assert!(!keyboard.is("acme-mouse"));
    assert!(!keyboard.is("acme-"));
}
