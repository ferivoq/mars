use super::*;
use crate::captures::*;
use crate::frame::Frames;
use crate::noise::NcKind;

use super::Generation::V1;
use super::Generation::V2;

fn v1(payload: &[u8]) -> Option<Heard> {
    Heard::in_payload(V1, Table::One, payload)
}

fn v2(payload: &[u8]) -> Option<Heard> {
    Heard::in_payload(V2, Table::One, payload)
}

fn payload_of(frame: &[u8]) -> Vec<u8> {
    let mut frames = Frames::default();
    frames.received(frame);
    frames.next().expect("a whole frame").payload
}

fn cell(level: u8) -> Cell {
    Cell {
        level,
        charging: false,
    }
}

fn slot(wire: u8) -> Slot {
    Slot::from_wire(wire).expect("a general setting's slot")
}

fn eq_held(preset: u8, steps: &[u8]) -> Heard {
    let values = EqValues::of(steps).expect("ten values at most");
    Heard::Eq(Some(Eq { preset, values }))
}

fn offer(values: usize, steps: u8, presets: &[u8]) -> Heard {
    Heard::EqOffer(EqOffer {
        values,
        steps,
        presets: presets.to_vec(),
    })
}

#[test]
fn the_protocol_reply_of_the_right_length_says_whether_table_two_is_there() {
    let xm3 = payload_of(XM3_PROTOCOL_FRAME);
    assert_eq!(v1(&xm3), Some(Heard::Protocol { table_two: true }));
    assert_eq!(v2(XM5_PROTOCOL), Some(Heard::Protocol { table_two: true }));
    let without = [0x01, 0x00, 0x03, 0x00, 0x30, 0x18, 0x00, 0x01];
    assert_eq!(v2(&without), Some(Heard::Protocol { table_two: false }));
}

#[test]
fn a_protocol_reply_of_the_other_generation_is_told_apart() {
    assert_eq!(v1(XM5_PROTOCOL), Some(Heard::OtherGeneration));
    assert_eq!(
        v2(&payload_of(XM3_PROTOCOL_FRAME)),
        Some(Heard::OtherGeneration)
    );
    let table_one_disabled = [0x01, 0x00, 0x03, 0x00, 0x30, 0x18, 0x01, 0x00];
    assert_eq!(v2(&table_one_disabled), Some(Heard::OtherGeneration));
}

#[test]
fn the_model_and_firmware_are_read_as_text_and_the_series_is_ignored() {
    let model = Heard::ModelName("WH-1000XM3".to_string());
    assert_eq!(v1(&payload_of(XM3_MODEL_FRAME)), Some(model));
    let firmware = Heard::Firmware("4.5.2".to_string());
    assert_eq!(v1(&payload_of(XM3_FIRMWARE_FRAME)), Some(firmware));
    assert_eq!(
        v2(XM5_MODEL),
        Some(Heard::ModelName("WF-1000XM5".to_string()))
    );
    assert_eq!(v2(XM5_FIRMWARE), Some(Heard::Firmware("6.1.0".to_string())));
    assert_eq!(v1(&payload_of(XM3_SERIES_FRAME)), None);
    assert_eq!(v1(&[0x05, 0x01, 0x04, b'a', b'b']), None);
    assert_eq!(v1(&[0x05, 0x01, 0x01, 0x07]), None);
}

#[test]
fn the_wh_1000xm3_lists_its_19_functions() {
    let listed = vec![
        0x11, 0xc1, 0x12, 0x13, 0x14, 0x30, 0x71, 0x62, 0x81, 0x42, 0x41, 0x51, 0xa1, 0xe1, 0xe2,
        0xd1, 0xd2, 0xf4, 0x39,
    ];
    let heard = v1(&payload_of(XM3_FUNCTIONS_FRAME));
    assert_eq!(heard, Some(Heard::Functions(Table::One, listed)));
}

#[test]
fn a_v2_list_holds_the_first_byte_of_each_two_byte_entry() {
    let one = v2(XM5_FUNCTIONS_ONE);
    let Some(Heard::Functions(Table::One, listed)) = one else {
        panic!("{one:?}");
    };
    assert_eq!(listed.len(), 46);
    assert!(
        [0x6b, 0x29, 0x2a, 0xfc, 0x50]
            .iter()
            .all(|id| listed.contains(id))
    );
    let two = Heard::in_payload(V2, Table::Two, XM5_FUNCTIONS_TWO);
    let ids = vec![
        0x42, 0x53, 0x54, 0xf1, 0x60, 0x61, 0xf2, 0x63, 0xf8, 0x32, 0x31,
    ];
    assert_eq!(two, Some(Heard::Functions(Table::Two, ids)));
    assert_eq!(v2(&[0x07, 0x00, 0x02, 0x10, 0xff]), None);
}

#[test]
fn the_wh_1000xm3_replies_decode_as_v1() {
    let noise = Noise::V1 {
        on: true,
        kind: NcKind::DualSingle,
        value: 2,
        voice: false,
        level: 0,
    };
    assert_eq!(
        v1(&payload_of(XM3_NOISE_FRAME)),
        Some(Heard::Noise(Some(noise)))
    );
    let single = Heard::BatterySingle(Some(cell(100)));
    assert_eq!(v1(&payload_of(XM3_BATTERY_FRAME)), Some(single));
    assert_eq!(v1(&payload_of(XM3_EQ_FRAME)), Some(eq_held(0x00, &[10; 6])));
    let presets = [
        0x00, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0xa0, 0xa1, 0xa2,
    ];
    assert_eq!(
        v1(&payload_of(XM3_EQ_OFFER_FRAME)),
        Some(offer(6, 21, &presets))
    );
    assert_eq!(v1(XM3_UPSCALING_ON), Some(Heard::Upscaling(true)));
    assert_eq!(v1(XM3_UPSCALING_HELD), Some(Heard::Upscaling(true)));
    assert_eq!(v1(XM3_CODEC), Some(Heard::Codec(0x10)));
    assert_eq!(v1(&[0x1b, 0x00, 0x02]), Some(Heard::Codec(0x02)));
    assert_eq!(v1(XM3_AUTO_POWER_OFF), Some(Heard::AutoPowerOff(0x00)));
    let codes = vec![0x00, 0x01, 0x02, 0x03, 0x11];
    assert_eq!(
        v1(XM3_AUTO_POWER_OFF_OFFER),
        Some(Heard::AutoPowerOffOffer(codes))
    );
    let voice = Heard::in_payload(V1, Table::Two, XM3_VOICE_GUIDANCE);
    assert_eq!(voice, Some(Heard::VoiceGuidance(true)));
}

#[test]
fn the_wh_1000xm3_general_settings_are_named_and_only_a_boolean_is_a_switch() {
    let touch = Heard::SwitchName(slot(0xd2), Some(Named::TouchControls));
    assert_eq!(v1(XM3_TOUCH_CONTROLS_NAME), Some(touch));
    let list = Heard::SwitchName(slot(0xd1), None);
    assert_eq!(v1(XM3_KEY_ASSIGNMENT_NAME), Some(list));
    assert_eq!(
        v1(XM3_TOUCH_CONTROLS),
        Some(Heard::Switch(slot(0xd2), true))
    );
    assert_eq!(v1(XM3_KEY_ASSIGNMENT), None);
}

#[test]
fn a_noise_off_notification_is_heard() {
    let noise = Noise::V1 {
        on: false,
        kind: NcKind::DualSingle,
        value: 2,
        voice: false,
        level: 0,
    };
    assert_eq!(
        v1(&payload_of(XM3_NOISE_OFF_FRAME)),
        Some(Heard::Noise(Some(noise)))
    );
}

#[test]
fn the_wf_1000xm5_replies_decode_as_v2() {
    let noise = Noise::V2 {
        on: false,
        ambient: true,
        voice: false,
        level: 20,
    };
    assert_eq!(v2(XM5_NOISE), Some(Heard::Noise(Some(noise))));
    let pair = Heard::BatteryPair {
        left: None,
        right: Some(cell(100)),
    };
    assert_eq!(v2(XM5_BATTERY_PAIR), Some(pair));
    assert_eq!(
        v2(XM5_BATTERY_CASE),
        Some(Heard::BatteryCase(Some(cell(53))))
    );
    let steps = [0x14, 0x0b, 0x0a, 0x0d, 0x09, 0x0c];
    assert_eq!(v2(XM5_EQ), Some(eq_held(0xa0, &steps)));
    assert_eq!(v2(XM5_UPSCALING), Some(Heard::Upscaling(true)));
    assert_eq!(v2(XM5_SPEAK_TO_CHAT), Some(Heard::SpeakToChat(false)));
    let tuning = Heard::SpeakToChatTuning {
        sensitivity: 0,
        timeout: 0,
    };
    assert_eq!(v2(XM5_SPEAK_TO_CHAT_TUNING), Some(tuning));
    assert_eq!(v2(XM5_AUTO_POWER_OFF), Some(Heard::AutoPowerOff(0x10)));
    assert_eq!(
        v2(XM5_PAUSE_WHEN_TAKEN_OFF),
        Some(Heard::PauseWhenTakenOff(true))
    );
    assert_eq!(v2(XM5_CODEC), Some(Heard::Codec(0x02)));
}

#[test]
fn the_wf_1000xm5_voice_guidance_is_heard_on_table_two() {
    let on = Heard::in_payload(V2, Table::Two, XM5_VOICE_GUIDANCE);
    assert_eq!(on, Some(Heard::VoiceGuidance(true)));
    let volume = Heard::in_payload(V2, Table::Two, XM5_VOICE_GUIDANCE_VOLUME);
    assert_eq!(volume, Some(Heard::VoiceGuidanceVolume(0)));
    let quieter = Heard::in_payload(V2, Table::Two, &[0x49, 0x20, 0xfe]);
    assert_eq!(quieter, Some(Heard::VoiceGuidanceVolume(-2)));
    let with_a_fourth_byte = Heard::in_payload(V2, Table::Two, &[0x47, 0x20, 0x02, 0x00]);
    assert_eq!(with_a_fourth_byte, Some(Heard::VoiceGuidanceVolume(2)));
}

#[test]
fn the_wf_1000xm5_general_settings_are_named_and_their_values_inverted() {
    let capture = Heard::SwitchName(slot(0xd1), Some(Named::CaptureVoice));
    assert_eq!(v2(XM5_CAPTURE_VOICE_NAME), Some(capture));
    let multipoint = Heard::SwitchName(slot(0xd2), Some(Named::Multipoint));
    assert_eq!(v2(XM5_MULTIPOINT_NAME), Some(multipoint));
    assert_eq!(
        v2(XM5_CAPTURE_VOICE),
        Some(Heard::Switch(slot(0xd1), false))
    );
    assert_eq!(v2(XM5_MULTIPOINT), Some(Heard::Switch(slot(0xd2), true)));
}

fn v1_name(name: &str, kind: u8) -> Vec<u8> {
    let length = u8::try_from(name.len()).expect("a short name");
    let mut payload = vec![0xd1, 0xd3, 0x02, length];
    payload.extend_from_slice(name.as_bytes());
    payload.extend_from_slice(&[0x00, kind]);
    payload
}

fn v2_name(name: &str, kind: u8) -> Vec<u8> {
    let length = u8::try_from(name.len()).expect("a short name");
    let mut payload = vec![0xd1, 0xd3, kind, 0x01, length];
    payload.extend_from_slice(name.as_bytes());
    payload.push(0x00);
    payload
}

#[test]
fn only_a_boolean_with_a_known_name_is_named() {
    let names = [
        ("TOUCH_PANEL_SETTING", Some(Named::TouchControls)),
        ("SIDETONE_SETTING", Some(Named::CaptureVoice)),
        ("MULTIPOINT_SETTING", Some(Named::Multipoint)),
        ("SOMETHING_ELSE_SETTING", None),
    ];
    for (name, named) in names {
        let held = Some(Heard::SwitchName(slot(0xd3), named));
        assert_eq!(v1(&v1_name(name, 0x01)), held, "{name}");
        assert_eq!(v2(&v2_name(name, 0x00)), held, "{name}");
        let list = Some(Heard::SwitchName(slot(0xd3), None));
        assert_eq!(v1(&v1_name(name, 0x02)), list, "{name}");
        assert_eq!(v2(&v2_name(name, 0x01)), list, "{name}");
    }
}

#[test]
fn both_equalizer_offers_of_the_captures_are_read() {
    let presets = [0x00, 0x30, 0x31, 0x32, 0x33, 0xa0, 0xa1, 0xa2];
    let clip = payload_of(LINKBUDS_CLIP_EQ_OFFER_FRAME);
    assert_eq!(v2(&clip), Some(offer(10, 13, &presets)));
    assert_eq!(v2(&clip[..clip.len() - 1]), None);
}

#[test]
fn the_linkbuds_clip_notification_holds_ten_values() {
    let heard = v2(&payload_of(LINKBUDS_CLIP_EQ_SOFT_FRAME));
    assert_eq!(heard, Some(eq_held(0x33, &[3, 4, 5, 7, 7, 7, 6, 6, 4, 3])));
}

#[test]
fn a_battery_level_of_zero_is_an_absent_bud() {
    let pair = Heard::BatteryPair {
        left: None,
        right: Some(cell(64)),
    };
    assert_eq!(v2(LINKBUDS_CLIP_BATTERY_PAIR), Some(pair));
    assert_eq!(
        v2(LINKBUDS_CLIP_BATTERY_CASE),
        Some(Heard::BatteryCase(Some(cell(60))))
    );
    assert_eq!(
        v1(&[0x11, 0x00, 0x00, 0x00]),
        Some(Heard::BatterySingle(None))
    );
    let v1_pair = Heard::BatteryPair {
        left: Some(cell(40)),
        right: None,
    };
    assert_eq!(v1(&[0x13, 0x01, 40, 0, 0, 0]), Some(v1_pair));
    assert_eq!(
        v1(&[0x11, 0x02, 70, 0]),
        Some(Heard::BatteryCase(Some(cell(70))))
    );
}

#[test]
fn status_frames_and_unbuilt_notifications_decode_to_nothing() {
    let v1_frames: [&[u8]; 6] = [
        &[0x53, 0x01, 0x00],
        &[0x63, 0x02, 0x00],
        &[0xe3, 0x01, 0x00],
        &[0xd3, 0xd1, 0x00],
        &[0xf3, 0x04, 0x00],
        &[0x15, 0x00, 0x00, 0x02],
    ];
    for payload in v1_frames {
        assert_eq!(v1(payload), None, "{payload:02x?}");
        assert_eq!(v2(payload), None, "{payload:02x?}");
    }
    assert_eq!(v1(&payload_of(XM3_EQ_BANDS_INFO_FRAME)), None);
    assert_eq!(v1(XM3_VOLUME), None);
    assert_eq!(v1(&[]), None);
}

#[test]
fn a_v2_noise_reply_of_the_conflicting_eight_byte_shape_holds_nothing() {
    let eight = [0x67, 0x17, 0x01, 0x01, 0x00, 0x02, 0x00, 0x14];
    assert_eq!(v2(&eight), Some(Heard::Noise(None)));
}
