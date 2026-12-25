use super::*;
use crate::captures::bytes;
use crate::frame;

const MODE_CONFIG_BYTES: usize = 39;

const NEVER_SENT: [(&str, &str); 42] = [
    (
        "01 05 00 02 04 01",
        "SET, the write that needs the vendor's sign-in",
    ),
    ("1f 03 00 01 00", "SET on the modes block"),
    ("12 09 01 00", "the device's public key"),
    ("12 13 05 00", "a key exchange"),
    ("12 18 01 00", "the identity resolving key"),
    ("12 1b 01 00", "a cloud challenge"),
    ("03 01 01 00", "the firmware update block"),
    (
        "03 02 05 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
        "a firmware update state change",
    ),
    (
        "04 01 05 07 00 aa bb cc dd ee 01",
        "connect to another device",
    ),
    ("04 02 05 06 aa bb cc dd ee 01", "disconnect a device"),
    ("04 03 05 06 aa bb cc dd ee 01", "remove a pairing"),
    ("04 07 05 00", "clear every pairing"),
    ("04 07 02 00", "clear every pairing, as a write"),
    ("04 07 01 00", "clear every pairing, as a read"),
    ("04 08 05 01 01", "open pairing mode"),
    ("04 08 05 01 00", "close pairing mode"),
    ("04 0a 05 00", "prepare a peer link"),
    ("04 0b 05 00", "peer mode"),
    (
        "04 0c 05 07 82 aa bb cc dd ee 01",
        "move the sound to another device",
    ),
    ("04 04 01 00", "list the paired devices"),
    ("04 05 01 06 aa bb cc dd ee 01", "read a paired device"),
    ("04 09 01 00", "read the device's own address"),
    ("00 06 01 00", "read the address"),
    ("00 07 01 00", "read the serial number"),
    ("00 0c 01 00", "read a secret-looking value"),
    ("00 11 01 00", "read the address again"),
    ("01 02 02 03 41 42 43", "rename the device"),
    ("07 04 05 01 00", "power off"),
    ("1f 09 05 00", "reset the modes"),
    ("1f 08 02 02 04 03", "overwrite the favourite modes"),
    ("1f 04 02 01 00", "overwrite the power-on mode"),
    ("01 0c 02 01 01", "write the set-up mark"),
    ("08 01 01 00", "the debug block"),
    ("06 01 05 00", "the call block"),
    ("05 03 05 01 01", "a media key"),
    ("09 02 02 02 01 37", "another notification bitmap"),
    ("09 01 01 00", "another function of the notification block"),
    (
        "1f 0a 02 05 02 00 02 01 01",
        "the live register, one source only",
    ),
    ("01 18 02 01 01", "auto pause, one source only"),
    ("01 1b 02 01 01", "auto answer, one source only"),
    (
        "01 0f 02 04 00 03 04 09",
        "the 700's presets, one source only",
    ),
    (
        "01 0e 02 01 01",
        "remember the last setting, one source only",
    ),
];

const NOT_ONE_WHOLE_FRAME: [&str; 7] = [
    "",
    "01 05",
    "01 05 02 02 04",
    "01 05 02 02 04 01 00",
    "02 02 01 00 02 02 01 00",
    "ff 55 02 00 ee 10",
    "02 02 11 00",
];

#[test]
fn every_frame_on_the_never_send_list_is_refused() {
    for (hex, what) in NEVER_SENT {
        assert!(frame_never_sent(&bytes(hex)), "{what}: {hex}");
    }
}

#[test]
fn a_mode_slot_is_never_overwritten() {
    let config = [0; MODE_CONFIG_BYTES];
    let write = frame::encoded(Address::MODE_CONFIG, Operator::SetGet, &config);
    assert!(frame_never_sent(&write.expect("a frame")));
    assert!(sendable(Address::MODE_CONFIG, Operator::SetGet, &config).is_err());
}

#[test]
fn what_is_not_one_whole_frame_with_plain_flags_is_refused() {
    for hex in NOT_ONE_WHOLE_FRAME {
        assert!(frame_never_sent(&bytes(hex)), "{hex}");
    }
}

#[test]
fn a_write_of_the_wrong_length_is_refused_and_one_of_the_right_length_passes() {
    assert!(!frame_never_sent(&bytes("01 05 02 02 04 01")));
    assert!(frame_never_sent(&bytes("01 05 02 03 04 01 00")));
    assert!(!frame_never_sent(&bytes("09 02 02 05 01 00 05 02 37")));
    assert!(frame_never_sent(&bytes("09 02 02 05 01 00 05 02 ff")));
    assert!(!frame_never_sent(&bytes("1f 03 05 02 02 00")));
    assert!(frame_never_sent(&bytes("1f 03 02 02 02 00")));
}

#[test]
fn a_refusal_names_the_function_and_the_operator() {
    let refused = sendable(Address::at(7, 4), Operator::Start, &[0]);
    let words = refused.expect_err("power off").to_string();
    assert_eq!(
        words,
        "[7.4] Start with 1 bytes is never sent to the accessory"
    );
}
