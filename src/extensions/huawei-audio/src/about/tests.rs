use serde_json::json;

use super::*;
use crate::frame;
use crate::ids;

const MODEL: &[u8] = b"BTFT0016";
const VERSION: &[u8] = b"1.0.1.129";
const SERIAL: &[u8] = b"0000000000000000";

fn about_of(tlvs: &[(u8, &[u8])]) -> About {
    let bytes = frame::encoded(ids::ABOUT_READ, tlvs).expect("a frame");
    About::in_frame(&frame::the_only_frame_in(&bytes).expect("a whole frame"))
}

#[test]
fn the_reply_gives_model_software_and_serial_from_their_tags() {
    let about = about_of(&[
        (0x03, b"ULC"),
        (0x07, VERSION),
        (0x09, SERIAL),
        (0x0a, b"BTFT0016-000147"),
        (0x0f, MODEL),
    ]);
    let lines = [
        json!({"key": "model", "name": "Model number", "value": "BTFT0016"}),
        json!({"key": "software", "name": "Software version", "value": "1.0.1.129"}),
        json!({"key": "serial", "name": "Serial number", "value": "0000000000000000"}),
    ];
    assert_eq!(about.lines(), lines);
}

#[test]
fn a_detail_the_reply_leaves_out_has_no_line() {
    let lines = about_of(&[(0x07, VERSION)]).lines();
    let line = json!({"key": "software", "name": "Software version", "value": "1.0.1.129"});
    assert_eq!(lines, [line]);
    assert!(About::default().lines().is_empty());
}

#[test]
fn text_ends_at_its_first_zero_byte_and_loses_the_blanks_around_it() {
    let about = about_of(&[(0x0f, b" BTFT0016 \0\0junk")]);
    assert_eq!(about.model.as_deref(), Some("BTFT0016"));
}

#[test]
fn text_that_cannot_be_printed_gives_no_line() {
    let unprintable: [&[u8]; 5] = [b"", b"   ", b"\x01\x47", b"\xff\xfe", "型号".as_bytes()];
    for value in unprintable {
        assert!(
            about_of(&[(0x0f, value)]).lines().is_empty(),
            "{value:02x?}"
        );
    }
}
