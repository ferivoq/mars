use super::*;
use crate::captures;
use crate::captures::bytes;
use crate::frame;
use crate::message::acknowledges;

fn frame_of(capture: &str) -> frame::Frame {
    frame::the_one_frame_in(&bytes(capture)).expect("a whole frame")
}

fn heard(capture: &str) -> Option<Heard> {
    Heard::in_frame(&frame_of(capture))
}

#[test]
fn a_ring_answer_lists_each_part_and_whether_it_rings() {
    let left = vec![(Part::Left, true), (Part::Right, false)];
    assert_eq!(heard(captures::BUILT_RING_LEFT_ON), Some(Heard::Ring(left)));
    let single = vec![(Part::Single, true)];
    assert_eq!(
        heard(captures::BUILT_RING_SINGLE_ON),
        Some(Heard::Ring(single))
    );
    assert_eq!(heard(captures::BUILT_RING_UNFIT), None);
    assert_eq!(ring(&[]), None);
    assert_eq!(ring(&[0]), Some(Vec::new()));
    assert_eq!(ring(&[2, 9, 1, 3, 2]), Some(vec![(Part::Right, false)]));
}

#[test]
fn the_two_mode_bytes_only_the_accessory_sends_are_read_and_never_sent() {
    let off = Heard::Noise {
        mode: NoiseMode::Off,
        strength: Some(Strength::Low),
    };
    assert_eq!(heard(captures::BUILT_NOISE_OFF_AS_ZERO), Some(off));
    let transparency = Heard::Noise {
        mode: NoiseMode::Transparency,
        strength: None,
    };
    assert_eq!(
        heard(captures::BUILT_NOISE_TRANSPARENCY_AS_FE),
        Some(transparency)
    );
    for byte in [0x00, 0xfe] {
        assert_eq!(NoiseMode::of_wire(byte), None, "{byte:#04x}");
        let payload = [allowed::NOISE_MODE_KIND, byte, 0];
        let sendable = allowed::allowed(allowed::SET_NOISE, &payload);
        assert!(!sendable, "{byte:#04x}");
    }
}

#[test]
fn a_frame_whose_control_word_carries_a_result_code_is_not_read() {
    assert_eq!(heard(captures::BUILT_BATTERY_NOT_OK), None);
    let mut refused = frame_of(captures::NOISE_HIGH);
    assert!(Heard::in_frame(&refused).is_some());
    refused.control |= 0x0010;
    assert_eq!(Heard::in_frame(&refused), None);
}

#[test]
fn a_command_is_read_whatever_its_bit_15() {
    let half = Charge {
        percent: 50,
        charging: false,
    };
    let left = Heard::Battery(vec![(Part::Left, half)]);
    assert_eq!(heard(captures::BUILT_BATTERY_PUSH_BIT_15_CLEAR), Some(left));
    let mut answer = frame_of(captures::LATENCY_ON);
    answer.command |= 0x8000;
    assert_eq!(Heard::in_frame(&answer), Some(Heard::LowLatency(true)));
}

#[test]
fn an_acknowledgement_is_its_sets_command_without_bit_15_under_the_same_fsn() {
    let ack = frame_of(captures::NOISE_ACK);
    assert!(acknowledges(&ack, allowed::SET_NOISE, 1));
    assert!(!acknowledges(&ack, allowed::SET_NOISE, 2));
    assert!(!acknowledges(&ack, allowed::SET_LOW_LATENCY, 1));
    let echo = frame_of(captures::SET_NOISE_OFF);
    assert!(!acknowledges(&echo, allowed::SET_NOISE, 1));
    let answer = frame_of(captures::EAR3_BATTERY_ALL);
    assert!(acknowledges(&answer, allowed::ASK_BATTERY, 1));
}
