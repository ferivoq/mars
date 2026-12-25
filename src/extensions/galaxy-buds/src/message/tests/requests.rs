use std::iter;

use super::*;
use crate::gestures::Gestures;

const FIRST_FLAG: Flag = Flag::VoiceDetect;
const FIRST_SETTING: Setting = Setting::Noise(NoiseMode::Off);
const FIRST_REQUEST: Request = Request::RingStart;
const ON_THE_LIST_AND_ASKED_EMPTY: [u8; 2] = [0x22, 0x29];

fn flag_after(flag: Flag) -> Option<Flag> {
    match flag {
        Flag::VoiceDetect => Some(Flag::SirenDetect),
        Flag::SirenDetect => Some(Flag::NoiseWithOneEarbud),
        Flag::NoiseWithOneEarbud => Some(Flag::AdjustSoundToFit),
        Flag::AdjustSoundToFit => Some(Flag::PauseMedia),
        Flag::PauseMedia => Some(Flag::InEarCalls),
        Flag::InEarCalls => None,
    }
}

fn setting_after(setting: Setting) -> Option<Setting> {
    let nothing_held = Sides::both(0);
    match setting {
        Setting::Noise(_) => Some(Setting::AmbientLevel(0)),
        Setting::AmbientLevel(_) => Some(Setting::AncLevel(0)),
        Setting::AncLevel(_) => Some(Setting::Balance(0)),
        Setting::Balance(_) => Some(Setting::Equalizer(EqPreset::Normal)),
        Setting::Equalizer(_) => Some(Setting::TouchHold {
            actions: nothing_held,
            assistants: None,
        }),
        Setting::TouchHold { .. } => Some(Setting::NoiseCycle(nothing_held)),
        Setting::NoiseCycle(_) => Some(Setting::Gestures(Gestures::in_status(0))),
        Setting::Gestures(_) => Some(Setting::Flag {
            flag: FIRST_FLAG,
            on: false,
        }),
        Setting::Flag { .. } => None,
    }
}

fn request_after(request: Request) -> Option<Request> {
    match request {
        Request::RingStart => Some(Request::RingStop),
        Request::RingStop => Some(Request::Ask(Detail::ModelNumber)),
        Request::Ask(Detail::ModelNumber) => Some(Request::Ask(Detail::SerialNumber)),
        Request::Ask(Detail::SerialNumber) => Some(Request::Ask(Detail::SoftwareVersion)),
        Request::Ask(Detail::SoftwareVersion) => Some(Request::Set(FIRST_SETTING)),
        Request::Set(_) => None,
    }
}

fn every_flag() -> Vec<Flag> {
    iter::successors(Some(FIRST_FLAG), |flag| flag_after(*flag)).collect()
}

fn with_every_value(kind: Setting) -> Vec<Setting> {
    let bytes = 0..=u8::MAX;
    let sides = bytes.clone().map(Sides::of_nibbles);
    match kind {
        Setting::Noise(_) => NoiseMode::ALL.iter().copied().map(Setting::Noise).collect(),
        Setting::AmbientLevel(_) => bytes.map(Setting::AmbientLevel).collect(),
        Setting::AncLevel(_) => bytes.map(Setting::AncLevel).collect(),
        Setting::Balance(_) => bytes.map(Setting::Balance).collect(),
        Setting::Equalizer(_) => {
            let presets = EqPreset::ALL.iter().copied();
            presets.map(Setting::Equalizer).collect()
        }
        Setting::TouchHold { .. } => {
            let with_and_without_assistants = sides.flat_map(|actions| {
                [None, Some(actions)].map(|assistants| Setting::TouchHold {
                    actions,
                    assistants,
                })
            });
            with_and_without_assistants.collect()
        }
        Setting::NoiseCycle(_) => sides.map(Setting::NoiseCycle).collect(),
        Setting::Gestures(_) => {
            let gestures = bytes.map(Gestures::in_status);
            gestures.map(Setting::Gestures).collect()
        }
        Setting::Flag { .. } => {
            let off_and_on = every_flag()
                .into_iter()
                .flat_map(|flag| [false, true].map(|on| Setting::Flag { flag, on }));
            off_and_on.collect()
        }
    }
}

fn every_setting() -> Vec<Setting> {
    let kinds = iter::successors(Some(FIRST_SETTING), |kind| setting_after(*kind));
    kinds.flat_map(with_every_value).collect()
}

fn detail_asked(request: Request) -> Option<Detail> {
    match request {
        Request::Ask(detail) => Some(detail),
        Request::Set(_) | Request::RingStart | Request::RingStop => None,
    }
}

fn every_request() -> Vec<Request> {
    let kinds = iter::successors(Some(FIRST_REQUEST), |kind| request_after(*kind));
    let mut requests: Vec<Request> = kinds
        .filter(|kind| !matches!(kind, Request::Set(_)))
        .collect();
    requests.extend(every_setting().into_iter().map(Request::Set));
    requests
}

#[test]
fn each_request_is_framed_with_its_id_and_value() {
    let hold = Sides { left: 2, right: 1 };
    let framed: [(Request, &[u8]); 10] = [
        (
            Request::Set(Setting::Noise(NoiseMode::Anc)),
            &[0xfd, 0x04, 0x00, 0x78, 0x01, 0xd1, 0x91, 0xdd],
        ),
        (
            Request::Set(Setting::Noise(NoiseMode::Adaptive)),
            &[0xfd, 0x04, 0x00, 0x78, 0x03, 0x93, 0xb1, 0xdd],
        ),
        (
            Request::Set(Setting::AmbientLevel(3)),
            &[0xfd, 0x04, 0x00, 0x84, 0x03, 0x3f, 0xe7, 0xdd],
        ),
        (
            Request::Set(Setting::Flag {
                flag: Flag::VoiceDetect,
                on: true,
            }),
            &[0xfd, 0x04, 0x00, 0x7a, 0x01, 0xb3, 0xf7, 0xdd],
        ),
        (
            Request::Set(Setting::Equalizer(EqPreset::Dynamic)),
            &[0xfd, 0x04, 0x00, 0x86, 0x03, 0x5d, 0x81, 0xdd],
        ),
        (
            Request::Set(Setting::TouchHold {
                actions: Sides { left: 1, right: 2 },
                assistants: None,
            }),
            &[0xfd, 0x05, 0x00, 0x92, 0x01, 0x02, 0x2a, 0x05, 0xdd],
        ),
        (
            Request::Set(Setting::TouchHold {
                actions: hold,
                assistants: Some(Sides { left: 0, right: 0 }),
            }),
            &[
                0xfd, 0x07, 0x00, 0x92, 0x02, 0x01, 0x00, 0x00, 0x51, 0xb8, 0xdd,
            ],
        ),
        (
            Request::Ask(Detail::SerialNumber),
            &[0xfd, 0x03, 0x00, 0x29, 0x4b, 0xb5, 0xdd],
        ),
        (
            Request::RingStart,
            &[0xfd, 0x03, 0x00, 0xa0, 0xea, 0xb5, 0xdd],
        ),
        (
            Request::RingStop,
            &[0xfd, 0x03, 0x00, 0xa1, 0xcb, 0xa5, 0xdd],
        ),
    ];
    for (request, bytes) in framed {
        assert_eq!(request.frame().as_deref(), Ok(bytes), "{request:?}");
    }
}

#[test]
fn the_lists_of_flags_and_details_leave_no_variant_out() {
    assert_eq!(every_flag(), Flag::ALL);
    let requests = every_request().into_iter();
    let asked: Vec<Detail> = requests.filter_map(detail_asked).collect();
    assert_eq!(asked, Detail::ALL);
}

#[test]
fn every_request_with_every_value_is_framed_and_none_under_an_id_that_is_never_sent() {
    for request in every_request() {
        let id = request.id();
        let frame = request.frame().expect("a request that may be sent");
        assert_eq!(frame[3], id, "{request:?}");
        let asked_empty =
            matches!(request, Request::Ask(_)) && ON_THE_LIST_AND_ASKED_EMPTY.contains(&id);
        assert_eq!(forbidden::never_sent(id), asked_empty, "{request:?}");
    }
}

#[test]
fn only_the_three_details_are_asked_and_each_with_an_empty_payload() {
    let asked: Vec<u8> = Detail::ALL.iter().map(|detail| detail.id()).collect();
    assert_eq!(asked, [0x22, 0x29, 0x68]);
    for &detail in Detail::ALL {
        let frame = Request::Ask(detail).frame();
        assert_eq!(frame.map(|frame| frame.len()), Ok(7), "{detail:?}");
    }
}
