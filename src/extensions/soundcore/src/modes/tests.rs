use super::*;
use crate::message::Request;

const Q30_HELD: [u8; 4] = [0x00, 0x01, 0x01, 0x00];
const PRO_HELD: [u8; 6] = [0x00, 0x30, 0x00, 0x00, 0x01, 0x01];
const NC_HELD: [u8; 7] = [0x00, 0x50, 0x01, 0x00, 0x01, 0x01, 0x03];

fn modes(layout: ModeLayout, bytes: &[u8]) -> SoundModes {
    SoundModes::read(layout, bytes).unwrap()
}

fn nc() -> SoundModes {
    modes(ModeLayout::Liberty4Nc, &NC_HELD)
}

fn frame_of(modes: SoundModes) -> Vec<u8> {
    Request::SetSoundModes(modes).frame().unwrap()
}

#[test]
fn a_layout_takes_its_own_bytes_from_the_front_and_needs_them_all() {
    let longer = [NC_HELD.as_slice(), &[0xaa]].concat();
    for &layout in ModeLayout::ALL {
        let count = layout.body_bytes();
        assert_eq!(modes(layout, &longer).body(), &longer[..count]);
        assert_eq!(SoundModes::read(layout, &longer[..count - 1]), None);
    }
}

#[test]
fn the_q30_offers_a_scene_only_while_cancelling_noise() {
    let cancelling = modes(ModeLayout::LifeQ30, &Q30_HELD);
    assert_eq!(cancelling.scene(), Some(1));
    assert_eq!(cancelling.adaptive(), None);
    assert_eq!(cancelling.manual_strength(), None);
    assert_eq!(cancelling.vocal(), None);
    assert_eq!(cancelling.wind_reduction(), None);
    assert_eq!(cancelling.with_ambient(AMBIENT_TRANSPARENCY).scene(), None);
    assert_eq!(cancelling.with_ambient(2).scene(), None);
}

#[test]
fn manual_noise_cancellation_offers_the_kind_the_strength_and_wind() {
    assert_eq!(nc().ambient(), AMBIENT_ANC);
    assert_eq!(nc().scene(), None);
    assert_eq!(nc().adaptive(), Some(false));
    assert_eq!(nc().manual_strength(), Some(5));
    assert_eq!(nc().vocal(), None);
    assert_eq!(nc().wind_reduction(), Some(true));
}

#[test]
fn adaptive_noise_cancellation_offers_no_strength() {
    let adaptive = nc().with_adaptive(true);
    assert_eq!(adaptive.adaptive(), Some(true));
    assert_eq!(adaptive.manual_strength(), None);
    assert_eq!(adaptive.wind_reduction(), Some(true));
}

#[test]
fn an_unknown_kind_of_noise_cancellation_offers_neither_kind_nor_strength() {
    let mut held = NC_HELD;
    held[3] = 2;
    let unknown = modes(ModeLayout::Liberty4Nc, &held);
    assert_eq!(unknown.adaptive(), None);
    assert_eq!(unknown.manual_strength(), None);
}

#[test]
fn transparency_offers_vocal_mode_and_wind() {
    let transparent = nc().with_ambient(AMBIENT_TRANSPARENCY);
    assert_eq!(transparent.vocal(), Some(true));
    assert_eq!(transparent.with_vocal(false).vocal(), Some(false));
    assert_eq!(transparent.wind_reduction(), Some(true));
    assert_eq!(transparent.adaptive(), None);
    assert_eq!(transparent.manual_strength(), None);
}

#[test]
fn normal_mode_offers_nothing_more() {
    let normal = nc().with_ambient(2);
    assert_eq!(normal.scene(), None);
    assert_eq!(normal.adaptive(), None);
    assert_eq!(normal.manual_strength(), None);
    assert_eq!(normal.vocal(), None);
    assert_eq!(normal.wind_reduction(), None);
}

#[test]
fn a_change_leaves_the_other_bytes_as_held() {
    let q30 = modes(ModeLayout::LifeQ30, &Q30_HELD);
    assert_eq!(q30.with_scene(2).body(), [0x00, 0x02, 0x01, 0x00]);
    let changed = [
        (nc().with_ambient(2), 0, 0x02),
        (nc().with_adaptive(true), 3, 0x01),
        (nc().with_vocal(false), 2, 0x00),
        (nc().with_wind_reduction(false), 4, 0x00),
    ];
    for (modes, at, byte) in changed {
        let mut expected = NC_HELD;
        expected[at] = byte;
        assert_eq!(modes.body(), expected);
    }
}

#[test]
fn a_manual_strength_keeps_the_adaptive_strength_beside_it() {
    let mut held = NC_HELD;
    held[1] = 0x53;
    let changed = modes(ModeLayout::Liberty4Nc, &held).with_manual_strength(2);
    assert_eq!(changed.body()[1], 0x23);
}

#[test]
fn wind_reduction_keeps_the_other_bits_of_its_byte() {
    let mut held = NC_HELD;
    held[4] = 0x02;
    let modes = modes(ModeLayout::Liberty4Nc, &held);
    assert_eq!(modes.wind_reduction(), Some(false));
    assert_eq!(modes.with_wind_reduction(true).body()[4], 0x03);
    assert_eq!(modes.with_wind_reduction(false).body()[4], 0x02);
}

#[test]
fn the_liberty_4_nc_set_to_normal_is_framed_with_everything_else_echoed() {
    let normal = nc().with_ambient(2);
    assert_eq!(normal.body(), [0x02, 0x50, 0x01, 0x00, 0x01, 0x01, 0x03]);
    assert_eq!(
        frame_of(normal),
        [
            0x08, 0xee, 0x00, 0x00, 0x00, 0x06, 0x81, 0x11, 0x00, 0x02, 0x50, 0x01, 0x00, 0x01,
            0x01, 0x03, 0xe6,
        ]
    );
}

#[test]
fn a_liberty_3_pro_body_is_framed_with_six_bytes() {
    let frame = frame_of(modes(ModeLayout::Liberty3Pro, &PRO_HELD));
    assert_eq!(frame.len(), 16);
    assert_eq!(frame[9..15], PRO_HELD);
}

#[test]
fn the_q30_bodies_are_framed_as_recorded() {
    let vectors = [
        ([0x02, 0x00, 0x01, 0x00], 0x8e),
        ([0x00, 0x01, 0x01, 0x00], 0x8d),
    ];
    for (body, sum) in vectors {
        let mut expected = vec![0x08, 0xee, 0x00, 0x00, 0x00, 0x06, 0x81, 0x0e, 0x00];
        expected.extend_from_slice(&body);
        expected.push(sum);
        assert_eq!(frame_of(modes(ModeLayout::LifeQ30, &body)), expected);
    }
}
