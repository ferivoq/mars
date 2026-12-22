use super::*;
use crate::captures::LIBERTY_3_PRO_STATE;
use crate::captures::LIBERTY_4_NC_STATE;
use crate::captures::LIBERTY_AIR_2_PRO_STATE;
use crate::captures::LIFE_P3_STATE;
use crate::captures::LIFE_Q30_LONGER_STATE;
use crate::captures::LIFE_Q30_PIANO_STATE;
use crate::captures::LIFE_Q30_STATE;
use crate::captures::P20I_STATE;
use crate::captures::P40I_STATE;
use crate::captures::Q20I_STATE;
use crate::captures::SPACE_A40_STATE;
use crate::captures::SPACE_ONE_STATE;
use crate::captures::SPACE_Q45_STATE;
use crate::frame::Frames;

const REDACTED_SERIAL: &str = "0000000000000000";
const EARBUDS: [(StateLayout, &[u8], usize); 3] = [
    (StateLayout::LifeP3, LIFE_P3_STATE, 122),
    (StateLayout::Liberty3Pro, LIBERTY_3_PRO_STATE, 140),
    (StateLayout::Liberty4Nc, LIBERTY_4_NC_STATE, 158),
];
const HEADER_ONLY_EARBUDS: [(StateLayout, &[u8], usize); 4] = [
    (StateLayout::P20i, P20I_STATE, 73),
    (StateLayout::P40i, P40I_STATE, 143),
    (StateLayout::SpaceA40, SPACE_A40_STATE, 131),
    (StateLayout::LibertyAir2Pro, LIBERTY_AIR_2_PRO_STATE, 84),
];
const HEADER_ONLY_HEADPHONES: [(StateLayout, &[u8], usize); 3] = [
    (StateLayout::SpaceOne, SPACE_ONE_STATE, 92),
    (StateLayout::SpaceQ45, SPACE_Q45_STATE, 135),
    (StateLayout::Q20i, Q20I_STATE, 39),
];
const LEFT_FIRMWARE: std::ops::Range<usize> = 6..11;
const RIGHT_FIRMWARE: std::ops::Range<usize> = 11..16;

fn body(capture: &[u8]) -> Vec<u8> {
    let mut frames = Frames::default();
    frames.received(capture);
    frames.next().unwrap().body
}

fn read(layout: StateLayout, capture: &[u8]) -> Reported {
    layout.read(&body(capture)).unwrap()
}

fn about(firmware: [Option<&str>; 2]) -> About {
    About {
        firmware: firmware.map(|side| side.map(str::to_string)),
        serial: Some(REDACTED_SERIAL.to_string()),
    }
}

fn pair(left: u8, right: u8, case: Option<u8>) -> Battery {
    Battery {
        left: Cell::read(left, 0),
        right: Cell::read(right, 0),
        case,
        tws: Some(Tws {
            host_is_right: true,
            both_connected: true,
        }),
        ..Battery::default()
    }
}

fn pair_cells(host_is_right: bool, left: (u8, u8), right: (u8, u8)) -> Battery {
    Battery {
        left: Cell::read(left.0, left.1),
        right: Cell::read(right.0, right.1),
        tws: Some(Tws {
            host_is_right,
            both_connected: true,
        }),
        ..Battery::default()
    }
}

fn flags(settings: &Settings) -> [Option<bool>; 3] {
    [Flag::TouchTone, Flag::WearDetection, Flag::WearingTone].map(|flag| settings.flag(flag))
}

#[test]
fn the_life_q30_captures_are_read() {
    let captures: [(&[u8], &str, u16, [u8; 4]); 3] = [
        (LIFE_Q30_STATE, "02.30", 0xfefe, [2, 0, 1, 0]),
        (LIFE_Q30_PIANO_STATE, "04.33", 0x000e, [0, 0, 0, 0]),
        (LIFE_Q30_LONGER_STATE, "05.19", 0x0000, [1, 1, 0, 0]),
    ];
    for (capture, firmware, preset, modes) in captures {
        let reported = read(StateLayout::LifeQ30, capture);
        let battery = Battery {
            single: Cell::read(5, 0),
            ..Battery::default()
        };
        assert_eq!(reported.battery, battery);
        assert_eq!(reported.about, about([Some(firmware), None]));
        let settings = reported.settings.unwrap();
        assert_eq!(settings.modes.body(), modes);
        assert_eq!(settings.equalizer, Some(preset));
        assert_eq!(flags(&settings), [None; 3]);
    }
}

#[test]
fn the_liberty_4_nc_capture_is_read() {
    let reported = read(StateLayout::Liberty4Nc, LIBERTY_4_NC_STATE);
    assert_eq!(reported.battery, pair(2, 4, Some(2)));
    assert_eq!(reported.about, about([Some("05.88"), Some("05.88")]));
    let settings = reported.settings.unwrap();
    assert_eq!(
        settings.modes.body(),
        [0x00, 0x50, 0x01, 0x00, 0x01, 0x01, 0x03]
    );
    assert_eq!(settings.equalizer, None);
    assert_eq!(flags(&settings), [Some(true), Some(false), Some(false)]);
}

#[test]
fn the_liberty_3_pro_capture_is_read() {
    let reported = read(StateLayout::Liberty3Pro, LIBERTY_3_PRO_STATE);
    assert_eq!(reported.battery, pair(4, 4, Some(4)));
    assert_eq!(reported.about, about([Some("04.96"), Some("04.96")]));
    let settings = reported.settings.unwrap();
    assert_eq!(settings.modes.body(), [0x02, 0x30, 0x00, 0x00, 0x01, 0x01]);
    assert_eq!(settings.equalizer, None);
    assert_eq!(flags(&settings), [Some(true), Some(true), Some(false)]);
}

#[test]
fn the_life_p3_gives_battery_and_about_but_no_settings() {
    let reported = read(StateLayout::LifeP3, LIFE_P3_STATE);
    assert_eq!(reported.battery, pair(4, 4, None));
    assert_eq!(reported.about, about([Some("02.61"), Some("02.61")]));
    assert_eq!(reported.settings, None);
}

#[test]
fn a_body_one_byte_short_of_its_layout_is_not_read() {
    let q30 = body(LIFE_Q30_STATE);
    assert!(StateLayout::LifeQ30.read(&q30[..60]).is_some());
    assert_eq!(StateLayout::LifeQ30.read(&q30[..59]), None);
    for (layout, capture, at_least) in EARBUDS {
        let body = body(capture);
        assert!(layout.read(&body[..at_least]).is_some(), "{layout:?}");
        assert_eq!(layout.read(&body[..at_least - 1]), None, "{layout:?}");
    }
}

#[test]
fn a_serial_that_is_not_letters_and_digits_is_not_read() {
    let mut q30 = body(LIFE_Q30_STATE);
    q30[44] = 0xc3;
    assert_eq!(StateLayout::LifeQ30.read(&q30), None);
    for (layout, capture, _) in EARBUDS {
        let mut body = body(capture);
        body[16] = 0xc3;
        assert_eq!(layout.read(&body), None, "{layout:?}");
    }
}

#[test]
fn a_malformed_firmware_is_not_read() {
    let mut q30 = body(LIFE_Q30_STATE);
    q30[41] = b'x';
    assert_eq!(StateLayout::LifeQ30.read(&q30), None);
    for (layout, capture, _) in EARBUDS {
        let mut body = body(capture);
        body[6] = b'x';
        assert_eq!(layout.read(&body), None, "{layout:?}");
    }
}

#[test]
fn earbuds_with_neither_firmware_are_not_read() {
    for (layout, capture, _) in EARBUDS {
        for fill in [0x00, 0xff] {
            let mut body = body(capture);
            body[LEFT_FIRMWARE.start..RIGHT_FIRMWARE.end].fill(fill);
            assert_eq!(layout.read(&body), None, "{layout:?}");
        }
    }
}

#[test]
fn earbuds_with_one_firmware_absent_are_read() {
    for (layout, capture, _) in EARBUDS {
        for fill in [0x00, 0xff] {
            for (absent, side) in [(LEFT_FIRMWARE, 0), (RIGHT_FIRMWARE, 1)] {
                let mut body = body(capture);
                body[absent].fill(fill);
                let firmware = layout.read(&body).unwrap().about.firmware;
                assert_eq!(firmware[side], None);
                assert!(firmware[1 - side].is_some());
            }
        }
    }
}

#[test]
fn earbuds_with_an_unknown_tws_host_are_not_read() {
    for (layout, capture, _) in EARBUDS {
        let mut body = body(capture);
        body[0] = 2;
        assert_eq!(layout.read(&body), None, "{layout:?}");
    }
}

#[test]
fn the_header_only_earbuds_give_battery_and_about_but_no_settings() {
    let fakes: [(StateLayout, &[u8], Battery, &str); 3] = [
        (
            StateLayout::P20i,
            P20I_STATE,
            pair_cells(false, (3, 0), (4, 0)),
            "14.43",
        ),
        (
            StateLayout::P40i,
            P40I_STATE,
            pair_cells(false, (4, 0), (2, 0)),
            "01.67",
        ),
        (
            StateLayout::SpaceA40,
            SPACE_A40_STATE,
            pair_cells(true, (5, 1), (3, 1)),
            "04.19",
        ),
    ];
    for (layout, fake, battery, firmware) in fakes {
        let reported = read(layout, fake);
        assert_eq!(reported.battery, battery, "{layout:?}");
        assert_eq!(reported.about, about([Some(firmware), Some(firmware)]));
        assert_eq!(reported.settings, None);
    }
}

#[test]
fn the_header_only_headphones_give_level_and_about_but_no_settings() {
    let fakes: [(StateLayout, &[u8], u8, &str); 3] = [
        (StateLayout::SpaceOne, SPACE_ONE_STATE, 5, "06.87"),
        (StateLayout::SpaceQ45, SPACE_Q45_STATE, 3, "02.34"),
        (StateLayout::Q20i, Q20I_STATE, 4, "00.26"),
    ];
    for (layout, fake, level, firmware) in fakes {
        let reported = read(layout, fake);
        let battery = Battery {
            single: Cell::read(level, 0),
            ..Battery::default()
        };
        assert_eq!(reported.battery, battery, "{layout:?}");
        assert_eq!(reported.about, about([Some(firmware), None]));
        assert_eq!(reported.settings, None);
    }
}

#[test]
fn only_the_q20i_reads_charging_from_its_second_byte() {
    let charging = [true, false, false];
    let layouts = [
        StateLayout::Q20i,
        StateLayout::SpaceOne,
        StateLayout::SpaceQ45,
    ];
    let fakes = [Q20I_STATE, SPACE_ONE_STATE, SPACE_Q45_STATE];
    for ((layout, fake), charging) in layouts.into_iter().zip(fakes).zip(charging) {
        let mut body = body(fake);
        body[1] = 1;
        let reported = layout.read(&body).unwrap();
        assert_eq!(reported.battery.single.charging, charging, "{layout:?}");
    }
}

#[test]
fn the_liberty_air_2_pro_gives_battery_alone() {
    let mut body = body(LIBERTY_AIR_2_PRO_STATE);
    body[2..6].copy_from_slice(&[4, 5, 0, 1]);
    let reported = StateLayout::LibertyAir2Pro.read(&body).unwrap();
    assert_eq!(reported.battery, pair_cells(false, (4, 0), (5, 1)));
    assert_eq!(reported.about, About::default());
    assert_eq!(reported.settings, None);
}

#[test]
fn a_header_only_body_one_byte_short_of_its_layout_is_not_read() {
    for &(layout, fake, at_least) in HEADER_ONLY_EARBUDS.iter().chain(&HEADER_ONLY_HEADPHONES) {
        let body = body(fake);
        assert!(layout.read(&body[..at_least]).is_some(), "{layout:?}");
        assert_eq!(layout.read(&body[..at_least - 1]), None, "{layout:?}");
    }
}

#[test]
fn header_only_earbuds_with_an_unknown_tws_host_are_not_read() {
    for (layout, fake, _) in HEADER_ONLY_EARBUDS {
        let mut body = body(fake);
        body[0] = 2;
        assert_eq!(layout.read(&body), None, "{layout:?}");
    }
}

#[test]
fn header_only_headphones_with_a_malformed_firmware_or_serial_are_not_read() {
    for (layout, fake, _) in HEADER_ONLY_HEADPHONES {
        for (at, byte) in [(3, b'x'), (7, 0xc3)] {
            let mut body = body(fake);
            body[at] = byte;
            assert_eq!(layout.read(&body), None, "{layout:?} {at}");
        }
    }
}
