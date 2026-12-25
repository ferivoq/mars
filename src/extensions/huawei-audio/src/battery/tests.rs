use super::*;
use crate::captures::BATTERY_ONE_FIGURE;
use crate::captures::BATTERY_PUSH_SE_4;
use crate::captures::BATTERY_RIGHT_CHARGING;
use crate::captures::BATTERY_SE_2;
use crate::captures::BATTERY_SE_2_LEFT_DOCKED;
use crate::captures::BATTERY_SE_4;
use crate::frame;
use crate::ids;

const NONE_CHARGING: Charging = Charging {
    left: Some(false),
    right: Some(false),
    case: Some(false),
    single: None,
};

fn parts(left: Option<u8>, right: Option<u8>, case: Option<u8>) -> Battery {
    Battery {
        left,
        right,
        case,
        single: None,
        charging: Charging::default(),
    }
}

fn one(single: Option<u8>, charging: Option<bool>) -> Battery {
    Battery {
        single,
        charging: Charging {
            single: charging,
            ..Charging::default()
        },
        ..Battery::default()
    }
}

fn battery_in(bytes: &[u8]) -> Option<Battery> {
    Battery::in_frame(
        &frame::the_only_frame_in(bytes).expect("a whole frame"),
        false,
    )
}

fn battery_of(tlvs: &[(u8, &[u8])]) -> Option<Battery> {
    battery_in(&frame::encoded(ids::BATTERY_READ, tlvs).expect("a frame"))
}

fn the_one_battery_of(tlvs: &[(u8, &[u8])]) -> Option<Battery> {
    let bytes = frame::encoded(ids::BATTERY_READ, tlvs).expect("a frame");
    Battery::in_frame(
        &frame::the_only_frame_in(&bytes).expect("a whole frame"),
        true,
    )
}

#[test]
fn a_captured_battery_frame_gives_left_right_and_case_with_none_charging() {
    let captured = [
        (BATTERY_SE_2, parts(Some(97), Some(97), Some(23))),
        (BATTERY_SE_4, parts(Some(100), Some(100), Some(84))),
        (BATTERY_PUSH_SE_4, parts(Some(98), Some(100), Some(84))),
    ];
    for (capture, battery) in captured {
        let battery = Battery {
            charging: NONE_CHARGING,
            ..battery
        };
        assert_eq!(battery_in(capture), Some(battery), "{capture:02x?}");
    }
}

#[test]
fn a_bud_reading_zero_in_the_closed_case_is_not_reported() {
    let docked = battery_in(BATTERY_SE_2_LEFT_DOCKED).expect("a battery");
    let figures = (docked.left, docked.right, docked.case);
    assert_eq!(figures, (None, Some(97), Some(23)));
}

#[test]
fn a_figure_over_100_is_not_reported() {
    let battery = battery_of(&[(2, &[101, 100, 255])]);
    assert_eq!(battery, Some(parts(None, Some(100), None)));
}

#[test]
fn a_reply_without_the_parts_gives_the_single_figure() {
    assert_eq!(battery_of(&[(1, &[55])]), Some(one(Some(55), None)));
    let two_parts = battery_of(&[(1, &[55]), (2, &[1, 2])]);
    assert_eq!(two_parts, Some(one(Some(55), None)));
    assert_eq!(battery_of(&[(1, &[0])]), Some(Battery::default()));
    let not_charging = one(Some(64), Some(false));
    assert_eq!(battery_in(BATTERY_ONE_FIGURE), Some(not_charging));
}

#[test]
fn a_frame_with_neither_figure_says_nothing() {
    assert_eq!(battery_of(&[]), None);
    assert_eq!(battery_of(&[(3, &[0, 0, 0])]), None);
    assert_eq!(battery_of(&[(0x7f, &[0, 1, 0x86, 0xa1])]), None);
}

#[test]
fn a_model_with_one_battery_reads_the_overall_figure_and_never_the_parts() {
    let both = the_one_battery_of(&[(1, &[64]), (2, &[16, 32, 48])]);
    assert_eq!(both, Some(one(Some(64), None)));
    assert_eq!(the_one_battery_of(&[(2, &[16, 32, 48])]), None);
    let whole = frame::the_only_frame_in(BATTERY_RIGHT_CHARGING).expect("a whole frame");
    let one_battery = Battery::in_frame(&whole, true);
    assert_eq!(one_battery, Some(one(Some(64), Some(true))));
}

#[test]
fn each_part_is_charging_when_its_byte_of_tag_3_is_1() {
    let battery = battery_in(BATTERY_RIGHT_CHARGING).expect("a battery");
    let charging = Charging {
        left: Some(false),
        right: Some(true),
        case: Some(false),
        single: None,
    };
    assert_eq!(battery.charging, charging);
    let figures = (battery.left, battery.right, battery.case);
    assert_eq!(figures, (Some(16), Some(32), Some(48)));
}

#[test]
fn a_charging_byte_that_is_neither_0_nor_1_and_a_tag_3_of_another_size_are_unknown() {
    let odd = battery_of(&[(2, &[50, 50, 50]), (3, &[1, 2, 0])]).expect("a battery");
    let charging = Charging {
        left: Some(true),
        right: None,
        case: Some(false),
        single: None,
    };
    assert_eq!(odd.charging, charging);
    for flags in [&[][..], &[1], &[0, 1], &[0, 0, 0, 0]] {
        let battery = battery_of(&[(2, &[50, 50, 50]), (3, flags)]).expect("a battery");
        assert_eq!(battery.charging, Charging::default(), "{flags:?}");
    }
    let no_flags = battery_of(&[(2, &[50, 50, 50])]).expect("a battery");
    assert_eq!(no_flags.charging, Charging::default());
}

#[test]
fn the_one_battery_is_charging_when_any_byte_of_tag_3_is_1() {
    let charging = |flags: &[u8]| {
        let battery = the_one_battery_of(&[(1, &[64]), (3, flags)]).expect("a battery");
        battery.charging.single
    };
    assert_eq!(charging(&[1]), Some(true));
    assert_eq!(charging(&[0]), Some(false));
    assert_eq!(charging(&[0, 0, 1]), Some(true));
    assert_eq!(charging(&[0, 0, 0]), Some(false));
    assert_eq!(charging(&[2]), None);
    assert_eq!(charging(&[]), None);
}
