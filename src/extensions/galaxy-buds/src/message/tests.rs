use super::*;
use crate::captures::BUDS_FE_EXTENDED_STATUS;
use crate::captures::BUDS2_EXTENDED_STATUS;
use crate::captures::BUDS2_PRO_EXTENDED_STATUS;
use crate::captures::BUDS4_PRO_EXTENDED_STATUS;
use crate::choices::EqPreset;
use crate::frame::Frames;
use crate::model::Family;
use crate::model::Model;
use crate::switch::Flag;
use crate::switch::Switch;

mod requests;

const NOISE_IN_EXTENDED_STATUS: usize = 12;
const WITH_CHARGING: [Family; 3] = [Family::Buds3Pro, Family::Buds4, Family::Buds4Pro];

fn features_of(family: Family) -> Features {
    let model = Model {
        family: Some(family),
    };
    model.features().expect("a supported family")
}

fn heard_by(family: Family, bytes: &[u8]) -> Option<Heard> {
    let mut frames = Frames::default();
    frames.received(bytes);
    Heard::in_frame(&frames.next()?, &features_of(family))
}

fn heard_in(bytes: &[u8]) -> Option<Heard> {
    heard_by(Family::Buds4Pro, bytes)
}

fn heard(id: u8, payload: &[u8]) -> Option<Heard> {
    heard_in(&frame::encoded(id, payload))
}

#[test]
fn the_captured_buds4_pro_extended_status_gives_battery_and_settings() {
    let Some(Heard::ExtendedStatus { battery, settings }) = heard_in(BUDS4_PRO_EXTENDED_STATUS)
    else {
        panic!("an extended status expected");
    };
    assert_eq!(
        battery,
        Battery {
            left: Some(70),
            right: Some(89),
            case: None,
        }
    );
    assert_eq!(settings.noise, Some(NoiseMode::Anc));
    assert_eq!(settings.ambient_level, Some(2));
    assert_eq!(settings.equalizer, Some(EqPreset::Normal));
    assert_eq!(settings.touch_hold, Sides { left: 2, right: 2 });
}

#[test]
fn the_other_captured_extended_statuses_give_their_batteries_and_own_settings() {
    let captures = [
        (
            Family::Buds2Pro,
            BUDS2_PRO_EXTENDED_STATUS,
            (100, 100, Some(88)),
        ),
        (Family::Buds2, BUDS2_EXTENDED_STATUS, (100, 100, Some(51))),
        (Family::BudsFe, BUDS_FE_EXTENDED_STATUS, (58, 89, None)),
    ];
    let voice_detect = Switch::Flag(Flag::VoiceDetect);
    for (family, capture, (left, right, case)) in captures {
        let Some(Heard::ExtendedStatus { battery, settings }) = heard_by(family, capture) else {
            panic!("an extended status expected");
        };
        assert_eq!(
            battery,
            Battery {
                left: Some(left),
                right: Some(right),
                case,
            }
        );
        let has_ambient_level = family == Family::Buds2;
        assert_eq!(settings.ambient_level.is_some(), has_ambient_level);
        let has_voice_detect = family == Family::Buds2Pro;
        assert_eq!(settings.switch(voice_detect).is_some(), has_voice_detect);
        assert_eq!(settings.anc_level, None, "{family:?}");
    }
}

#[test]
fn an_extended_status_too_short_for_the_noise_mode_is_nothing() {
    let whole = &BUDS4_PRO_EXTENDED_STATUS[4..];
    let without_noise_mode = &whole[..NOISE_IN_EXTENDED_STATUS];
    let with_noise_mode = &whole[..=NOISE_IN_EXTENDED_STATUS];
    for &family in Family::ALL {
        let short = frame::encoded(EXTENDED_STATUS, without_noise_mode);
        assert_eq!(heard_by(family, &short), None, "{family:?}");
        let long_enough = frame::encoded(EXTENDED_STATUS, with_noise_mode);
        assert!(heard_by(family, &long_enough).is_some(), "{family:?}");
    }
}

#[test]
fn a_status_gives_battery_and_who_charges() {
    assert_eq!(
        heard(STATUS, &[1, 80, 75, 1, 1, 0x13, 60, 0x14]),
        Some(Heard::Status {
            battery: Battery {
                left: Some(80),
                right: Some(75),
                case: Some(60),
            },
            charging: Charging {
                left: true,
                right: true,
                case: false,
            },
        })
    );
    assert_eq!(
        heard(STATUS, &[1, 80, 75, 1, 1, 0x13, 60, 0x01]),
        Some(Heard::Status {
            battery: Battery {
                left: Some(80),
                right: Some(75),
                case: Some(60),
            },
            charging: Charging {
                left: false,
                right: false,
                case: true,
            },
        })
    );
}

#[test]
fn a_model_whose_charging_byte_is_not_known_reports_battery_and_nobody_charging() {
    let with_charging_byte = frame::encoded(STATUS, &[1, 80, 75, 1, 1, 0x13, 60, 0x15]);
    let battery = Battery {
        left: Some(80),
        right: Some(75),
        case: Some(60),
    };
    let everyone = Charging {
        left: true,
        right: true,
        case: true,
    };
    for &family in Family::ALL {
        let reads_charging = WITH_CHARGING.contains(&family);
        assert_eq!(features_of(family).charging, reads_charging, "{family:?}");
        let charging = if reads_charging {
            everyone
        } else {
            Charging::default()
        };
        assert_eq!(
            heard_by(family, &with_charging_byte),
            Some(Heard::Status { battery, charging }),
            "{family:?}"
        );
    }
}

#[test]
fn a_status_that_ends_before_the_charging_byte_gives_battery_and_nobody_charging() {
    let without_charging_byte = frame::encoded(STATUS, &[1, 80, 75, 1, 1, 0x13, 60]);
    let without_case = frame::encoded(STATUS, &[1, 80, 75, 1, 1, 0x13]);
    let battery = Battery {
        left: Some(80),
        right: Some(75),
        case: Some(60),
    };
    let charging = Charging::default();
    for &family in Family::ALL {
        assert_eq!(
            heard_by(family, &without_charging_byte),
            Some(Heard::Status { battery, charging }),
            "{family:?}"
        );
        assert_eq!(heard_by(family, &without_case), None, "{family:?}");
    }
}

#[test]
fn a_bud_that_is_away_or_a_level_past_100_has_no_battery() {
    let Some(Heard::Status { battery, .. }) = heard(STATUS, &[1, 80, 0, 1, 1, 0x10, 0, 0]) else {
        panic!("a status expected");
    };
    assert_eq!(
        battery,
        Battery {
            left: Some(80),
            right: None,
            case: None,
        }
    );
    let Some(Heard::Status { battery, .. }) = heard(STATUS, &[1, 255, 100, 1, 1, 0x11, 101, 0])
    else {
        panic!("a status expected");
    };
    assert_eq!(
        battery,
        Battery {
            left: None,
            right: Some(100),
            case: None,
        }
    );
}

#[test]
fn a_noise_change_names_the_new_mode() {
    assert_eq!(
        heard(NOISE_CHANGED, &[2]),
        Some(Heard::NoiseChanged(NoiseMode::Ambient))
    );
    assert_eq!(
        heard(NOISE_CHANGED, &[3, 1]),
        Some(Heard::NoiseChanged(NoiseMode::Adaptive))
    );
    assert_eq!(heard(NOISE_CHANGED, &[9]), None);
    assert_eq!(heard(NOISE_CHANGED, &[]), None);
}

#[test]
fn an_acknowledgement_of_a_set_brings_the_value_the_buds_hold() {
    assert_eq!(
        heard(ACKNOWLEDGED, &[0x84, 3]),
        Some(Heard::Acknowledged(Setting::AmbientLevel(3)))
    );
    assert_eq!(
        heard(ACKNOWLEDGED, &[0x6e, 0]),
        Some(Heard::Acknowledged(Setting::Flag {
            flag: Flag::InEarCalls,
            on: true,
        }))
    );
    let never_read: [&[u8]; 4] = [&[0x78, 0], &[0x50, 0], &[0x84], &[]];
    for payload in never_read {
        assert_eq!(heard(ACKNOWLEDGED, payload), None, "{payload:?}");
    }
}

#[test]
fn an_answer_about_the_earbuds_is_heard_under_the_id_that_asked() {
    let mut serials = b"R3AB12CDEFGR3AB12CDEFH".to_vec();
    assert_eq!(
        heard(0x29, &serials),
        Some(Heard::Answered(Answer {
            detail: Detail::SerialNumber,
            left: Some("R3AB12CDEFG".into()),
            right: Some("R3AB12CDEFH".into()),
        }))
    );
    serials.pop();
    assert_eq!(heard(0x29, &serials), None);
}

#[test]
fn the_buds_stopping_the_ring_and_other_messages() {
    assert_eq!(heard(RING_STOP, &[]), Some(Heard::RingStopped));
    assert_eq!(heard(0xc2, &[0x20, 0, 0]), None);
}
