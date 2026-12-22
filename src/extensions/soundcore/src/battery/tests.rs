use serde_json::json;

use super::*;

fn pair(tws: Option<Tws>) -> Battery {
    Battery {
        left: Cell::read(2, 1),
        right: Cell::read(4, 1),
        case: Some(3),
        tws,
        ..Battery::default()
    }
}

#[test]
fn a_level_is_twenty_percent_a_step() {
    for level in 0..=5 {
        assert_eq!(percent(Some(level)), Some(level * 20));
    }
}

#[test]
fn a_level_above_five_or_never_heard_has_no_percent() {
    assert_eq!(percent(Some(6)), None);
    assert_eq!(percent(Some(0xff)), None);
    assert_eq!(percent(None), None);
}

#[test]
fn only_one_means_charging() {
    assert!(Cell::read(1, 1).charging);
    for byte in [0, 2, 0xff] {
        assert!(!Cell::read(1, byte).charging);
    }
}

#[test]
fn a_pair_without_a_tws_report_shows_both_buds() {
    let view = pair(None).shown().levels();
    assert_eq!(
        view,
        json!({"single": null, "left": 40, "right": 80, "case": 60})
    );
}

#[test]
fn a_bud_that_is_neither_host_nor_connected_has_no_level() {
    let right_alone = pair(Some(Tws {
        host_is_right: true,
        both_connected: false,
    }));
    assert_eq!(
        right_alone.shown().levels(),
        json!({"single": null, "left": null, "right": 80, "case": 60})
    );
    assert_eq!(
        right_alone.shown().charging(),
        json!({"single": false, "left": false, "right": true, "case": false})
    );
    let left_alone = pair(Some(Tws {
        host_is_right: false,
        both_connected: false,
    }));
    assert_eq!(left_alone.shown().levels()["right"], json!(null));
    assert_eq!(left_alone.shown().levels()["left"], json!(40));
}

#[test]
fn a_tws_report_names_the_host_and_whether_both_are_connected() {
    let tws = Tws {
        host_is_right: true,
        both_connected: true,
    };
    assert_eq!(Tws::read(&[1, 1]), Some(tws));
    let tws = Tws {
        host_is_right: false,
        both_connected: false,
    };
    assert_eq!(Tws::read(&[0, 0]), Some(tws));
}

#[test]
fn a_tws_report_with_another_host_or_length_is_not_read() {
    for bytes in [&[2, 1][..], &[], &[1], &[1, 1, 1]] {
        assert_eq!(Tws::read(bytes), None, "{bytes:?}");
    }
}
