use super::*;

const LONG_BODY: [u8; 10] = [0; 10];

fn passes(id: Command, body: &[u8]) -> bool {
    let sendable = sendable(id, body).is_ok();
    assert_eq!(!frame_never_sent(&frame::to_device(id, body)), sendable);
    sendable
}

#[test]
fn every_named_command_is_refused_with_any_body() {
    let bodies: [&[u8]; 4] = [&[], &[0], &[1], &LONG_BODY];
    for &id in NAMED {
        for body in bodies {
            assert!(!passes(id, body), "{id:02x?} {body:02x?}");
        }
    }
}

#[test]
fn the_state_is_asked_for_with_an_empty_body_only() {
    assert!(passes(command::STATE, &[]));
    assert!(!passes(command::STATE, &[0]));
}

#[test]
fn sound_modes_are_set_with_the_body_lengths_of_the_three_layouts_only() {
    for length in 0..=10 {
        let body = vec![0; length];
        let expected = [4, 6, 7].contains(&length);
        assert_eq!(
            passes(command::SET_SOUND_MODES, &body),
            expected,
            "{length}"
        );
    }
}

#[test]
fn the_equalizer_is_set_with_ten_bytes_only() {
    for length in 0..=12 {
        let body = vec![0; length];
        let expected = length == 10;
        assert_eq!(passes(command::SET_EQUALIZER, &body), expected, "{length}");
    }
}

#[test]
fn a_flag_is_set_with_one_byte_that_is_zero_or_one() {
    let flags = [
        command::SET_WEAR_DETECTION,
        command::SET_TOUCH_TONE,
        command::SET_WEARING_TONE,
    ];
    for id in flags {
        assert!(passes(id, &[0]));
        assert!(passes(id, &[1]));
        assert!(!passes(id, &[2]));
        assert!(!passes(id, &[]));
        assert!(!passes(id, &[0, 0]));
    }
}

#[test]
fn bytes_that_are_not_a_frame_to_the_device_are_never_sent() {
    assert!(frame_never_sent(&[]));
    assert!(frame_never_sent(b"not a frame"));
    assert!(frame_never_sent(&frame::from_device(command::STATE, &[])));
}

#[test]
fn a_refusal_names_the_command_and_the_body_length() {
    let refused = sendable([0x10, 0x89], &[0; 3]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "0x10 0x89 with a body of 3 bytes is never sent to the accessory"
    );
}
