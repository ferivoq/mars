use super::*;
use crate::captures::BATTERY_READ_REQUEST;
use crate::captures::EMPTY_DEVICE_MANAGEMENT_REPLY;
use crate::captures::HI_FI_PRESET;
use crate::captures::PINCH_OFF;
use crate::captures::SELECT_CUSTOM_PRESET;
use crate::captures::SET_DOUBLE_TAP_IN_CALL_ANSWER;
use crate::captures::SET_DOUBLE_TAP_IN_CALL_OFF;
use crate::gesture::Gesture;
use crate::gesture::Side;
use crate::request::NoiseMode;
use crate::request::Read;
use crate::request::Request;
use crate::request::Setting;
use crate::switch::Switch;

const LISTED: [(u8, u8); 14] = [
    (0x01, 0x0d),
    (0x01, 0x01),
    (0x01, 0x0e),
    (0x01, 0x0f),
    (0x01, 0x13),
    (0x01, 0x28),
    (0x01, 0x39),
    (0x2b, 0x33),
    (0x2b, 0x32),
    (0x2b, 0x2e),
    (0x2b, 0x31),
    (0x2b, 0x92),
    (0x2b, 0x5d),
    (0x0c, 0x01),
];
const LISTED_SERVICES: [u8; 5] = [0x09, 0x28, 0x0a, 0x2c, 0x1c];

fn listed() -> Vec<Id> {
    let ids = LISTED.into_iter();
    let ids = ids.map(|(service, command)| Id::new(service, command));
    let services = LISTED_SERVICES.into_iter();
    let every_command =
        services.flat_map(|service| (0..=u8::MAX).map(move |command| Id::new(service, command)));
    ids.chain(every_command).collect()
}

fn framed(id: Id, tlvs: &[(u8, &[u8])]) -> Vec<u8> {
    frame::encoded(id, tlvs).expect("a frame")
}

#[test]
fn every_id_on_the_never_send_list_is_refused_with_and_without_values() {
    for id in listed() {
        let refused = Err(NeverSent::OnTheList(id.service, id.command));
        for values in [&[][..], &[(1, 0)], &[(1, 1)], &[(1, 1), (2, 1)]] {
            assert_eq!(sendable(id, values), refused, "{id:?} {values:?}");
        }
        assert!(frame_never_sent(&framed(id, &[])), "{id:?}");
        assert!(frame_never_sent(&framed(id, &[(1, &[1])])), "{id:?}");
    }
}

#[test]
fn custom_equalizer_writes_and_deletes_are_never_sent() {
    let value: &[u8] = &[1];
    let delete = [
        (1, value),
        (2, value),
        (3, value),
        (4, value),
        (5, &[2][..]),
    ];
    assert!(frame_never_sent(&framed(ids::EQUALIZER_WRITE, &delete)));
    assert!(frame_never_sent(SELECT_CUSTOM_PRESET));
    assert!(frame_never_sent(HI_FI_PRESET));
}

#[test]
fn in_call_options_pinch_and_device_management_frames_are_never_sent() {
    let captured = [
        SET_DOUBLE_TAP_IN_CALL_OFF,
        SET_DOUBLE_TAP_IN_CALL_ANSWER,
        PINCH_OFF,
        EMPTY_DEVICE_MANAGEMENT_REPLY,
    ];
    for bytes in captured {
        assert!(frame_never_sent(bytes), "{bytes:02x?}");
    }
}

#[test]
fn a_sendable_id_with_other_tags_is_not_built() {
    let not_built = Err(NeverSent::NotBuilt(0x01, 0x1f));
    assert_eq!(sendable(ids::DOUBLE_TAP_WRITE, &[(4, 1)]), not_built);
    let both_sides = sendable(ids::DOUBLE_TAP_WRITE, &[(1, 1), (2, 1)]);
    assert_eq!(both_sides, not_built);
    assert_eq!(sendable(ids::DOUBLE_TAP_WRITE, &[]), not_built);
    assert_eq!(sendable(ids::DOUBLE_TAP_WRITE, &[(1, 1)]), Ok(()));
}

#[test]
fn a_read_that_carries_a_value_is_never_sent() {
    let not_built = Err(NeverSent::NotBuilt(0x2b, 0x6c));
    assert_eq!(sendable(ids::LOW_LATENCY, &[(2, 0)]), Ok(()));
    assert_eq!(sendable(ids::LOW_LATENCY, &[(2, 1)]), not_built);
    assert!(!frame_never_sent(&framed(ids::LOW_LATENCY, &[(2, &[])])));
    assert!(frame_never_sent(&framed(ids::LOW_LATENCY, &[(2, &[1])])));
    let reads = SENT.iter();
    for sent in reads.filter(|sent| sent.bytes_in_each_value == NO_VALUE) {
        for tags in sent.tag_lists {
            for filled in 0..tags.len() {
                let tlvs = tags.iter().enumerate().map(|(at, &tag)| {
                    let value: &[u8] = if at == filled { &[1] } else { &[] };
                    (tag, value)
                });
                let bytes = framed(sent.id, &tlvs.collect::<Vec<_>>());
                assert!(frame_never_sent(&bytes), "{:?} {tags:?} {filled}", sent.id);
            }
        }
    }
}

#[test]
fn a_write_with_an_empty_value_or_one_of_another_size_is_never_sent() {
    let never_sent = |id: Id, tlvs: &[(u8, &[u8])]| frame_never_sent(&framed(id, tlvs));
    assert!(never_sent(ids::NOISE_WRITE, &[(1, &[])]));
    assert!(never_sent(ids::NOISE_WRITE, &[(1, &[1])]));
    assert!(never_sent(ids::NOISE_WRITE, &[(1, &[1, 0xff, 0])]));
    assert!(never_sent(ids::LOW_LATENCY, &[(1, &[])]));
    assert!(never_sent(ids::AUTO_PAUSE_WRITE, &[(1, &[1, 1])]));
    assert!(never_sent(ids::SWIPE_WRITE, &[(1, &[0]), (2, &[])]));
    let right = framed(ids::NOISE_WRITE, &[(1, &[1, 0xff])]);
    assert!(!frame_never_sent(&right));
}

#[test]
fn a_value_of_128_bytes_is_never_sent() {
    let mut bytes = vec![0x5a, 0x00, 0x86, 0x00, 0x2b, 0x49, 0x01, 0x81, 0x00];
    bytes.resize(bytes.len() + 128, 0);
    let crc = frame::crc16(&bytes);
    bytes.extend_from_slice(&crc.to_be_bytes());
    assert!(frame::the_only_frame_in(&bytes).is_some());
    assert!(frame_never_sent(&bytes));
}

#[test]
fn anything_but_one_whole_unsliced_frame_is_never_sent() {
    assert!(!frame_never_sent(BATTERY_READ_REQUEST));
    let mut sliced = BATTERY_READ_REQUEST[..BATTERY_READ_REQUEST.len() - 2].to_vec();
    sliced[3] = 1;
    let crc = frame::crc16(&sliced);
    sliced.extend_from_slice(&crc.to_be_bytes());
    let half = &BATTERY_READ_REQUEST[..7];
    let two = [BATTERY_READ_REQUEST, BATTERY_READ_REQUEST].concat();
    for bytes in [&sliced[..], half, &two, &[]] {
        assert!(frame_never_sent(bytes), "{bytes:02x?}");
    }
}

fn every_request() -> Vec<Request> {
    let switches = [Switch::AutoPause, Switch::LowLatency, Switch::SoundQuality];
    let mut reads = vec![Read::Battery, Read::About, Read::Noise, Read::Equalizer];
    reads.extend(switches.map(Switch::read));
    reads.extend(Gesture::ALL.map(Read::Gesture));
    let mut settings = vec![Setting::Equalizer(0), Setting::Equalizer(u8::MAX)];
    for mode in NoiseMode::ALL {
        let levels = [None, Some(0), Some(1), Some(2), Some(3)];
        settings.extend(levels.map(|level| Setting::Noise { mode, level }));
    }
    for switch in switches {
        settings.extend([false, true].map(|on| Setting::Switch(switch, on)));
    }
    for gesture in Gesture::ALL {
        let sides: &[Side] = if gesture == Gesture::Swipe {
            &[Side::Both]
        } else {
            &[Side::Left, Side::Right]
        };
        settings.extend(sides.iter().map(|&side| Setting::Gesture {
            gesture,
            side,
            code: 0xff,
        }));
    }
    let reads = reads.into_iter().map(Request::Read);
    reads
        .chain(settings.into_iter().map(Request::Set))
        .collect()
}

#[test]
fn every_request_that_can_be_built_passes() {
    for request in every_request() {
        let bytes = request.frame().expect("a request that may be sent");
        assert!(!frame_never_sent(&bytes), "{request:?}");
    }
}
