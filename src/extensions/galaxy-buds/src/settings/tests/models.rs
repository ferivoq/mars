use super::*;
use crate::captures::BUDS_FE_EXTENDED_STATUS;
use crate::captures::BUDS2_EXTENDED_STATUS;
use crate::captures::BUDS2_PRO_EXTENDED_STATUS;

const BUDS4_PAYLOAD_BYTES: usize = 60;
const BUDS3_PRO_PAYLOAD_BYTES: usize = 51;
const EVERY_FLAG: [Switch; 6] = [
    VOICE_DETECT,
    SIREN_DETECT,
    NOISE_WITH_ONE_EARBUD,
    ADJUST_SOUND_TO_FIT,
    PAUSE_MEDIA,
    IN_EAR_CALLS,
];

fn sample(bytes: usize, held: &[(usize, u8)]) -> Vec<u8> {
    let mut payload = vec![0; bytes];
    for &(at, byte) in held {
        payload[at] = byte;
    }
    payload
}

fn reported(settings: &Settings) -> Vec<(Switch, bool)> {
    let switches = EVERY_FLAG.into_iter();
    switches
        .filter_map(|switch| Some((switch, settings.switch(switch)?)))
        .collect()
}

#[test]
fn the_buds2_capture_gives_its_ambient_level_balance_and_one_switch() {
    let payload = payload_of(BUDS2_EXTENDED_STATUS);
    assert_eq!(payload.len(), 37);
    let settings = settings_of(StatusLayout::BUDS2, &payload);
    assert_eq!(settings.noise, Some(NoiseMode::Anc));
    assert_eq!(settings.equalizer, Some(EqPreset::Dynamic));
    assert_eq!(settings.touch_hold, Sides { left: 2, right: 2 });
    assert_eq!(settings.ambient_level, Some(1));
    assert_eq!(settings.anc_level, None);
    assert_eq!(settings.balance, Some(16));
    assert_eq!(reported(&settings), [(NOISE_WITH_ONE_EARBUD, false)]);
}

#[test]
fn buds2_report_noise_with_one_earbud_from_status_revision_3_on() {
    let mut payload = payload_of(BUDS2_EXTENDED_STATUS);
    payload[28] = 1;
    let late = settings_of(StatusLayout::BUDS2, &payload);
    assert_eq!(late.switch(NOISE_WITH_ONE_EARBUD), Some(true));
    payload[0] = 3;
    let from = settings_of(StatusLayout::BUDS2, &payload);
    assert_eq!(from.switch(NOISE_WITH_ONE_EARBUD), Some(true));
    payload[0] = 2;
    let before = settings_of(StatusLayout::BUDS2, &payload);
    assert_eq!(before.switch(NOISE_WITH_ONE_EARBUD), None);
    assert_eq!(before.switched(NOISE_WITH_ONE_EARBUD, false), None);
    assert_eq!(before.balance, Some(16));
}

#[test]
fn the_buds2_pro_capture_gives_its_balance_and_two_switches_and_no_level() {
    let payload = payload_of(BUDS2_PRO_EXTENDED_STATUS);
    assert_eq!(payload.len(), 46);
    let settings = settings_of(StatusLayout::BUDS2_PRO, &payload);
    assert_eq!(settings.noise, Some(NoiseMode::Off));
    assert_eq!(settings.equalizer, Some(EqPreset::BassBoost));
    assert_eq!(settings.touch_hold, Sides { left: 2, right: 2 });
    assert_eq!(settings.ambient_level, None);
    assert_eq!(settings.anc_level, None);
    assert_eq!(settings.balance, Some(16));
    assert_eq!(
        reported(&settings),
        [(VOICE_DETECT, true), (NOISE_WITH_ONE_EARBUD, true)]
    );
}

#[test]
fn the_buds_fe_capture_gives_the_noise_mode_and_nothing_past_the_head() {
    let payload = payload_of(BUDS_FE_EXTENDED_STATUS);
    assert_eq!(payload.len(), 46);
    let settings = settings_of(StatusLayout::BUDS_FE, &payload);
    assert_eq!(settings.noise, Some(NoiseMode::Off));
    assert_eq!(settings.touch_hold, Sides { left: 3, right: 3 });
    assert_eq!(settings.ambient_level, None);
    assert_eq!(settings.anc_level, None);
    assert_eq!(settings.balance, None);
    assert!(reported(&settings).is_empty());
}

#[test]
fn a_buds3_pro_status_gives_its_anc_level_balance_and_two_switches() {
    let held = [(0, 4), (9, 2), (11, 0x21), (12, 3), (23, 2), (24, 3)];
    let mut payload = sample(BUDS3_PRO_PAYLOAD_BYTES, &held);
    payload[25] = 14;
    payload[26] = 1;
    let settings = settings_of(StatusLayout::BUDS3_PRO, &payload);
    assert_eq!(settings.noise, Some(NoiseMode::Adaptive));
    assert_eq!(settings.equalizer, Some(EqPreset::Soft));
    assert_eq!(settings.touch_hold, Sides { left: 2, right: 1 });
    assert_eq!(settings.ambient_level, None);
    assert_eq!(settings.anc_level, Some(3));
    assert_eq!(settings.balance, Some(14));
    assert_eq!(
        reported(&settings),
        [(VOICE_DETECT, true), (NOISE_WITH_ONE_EARBUD, false)]
    );
}

#[test]
fn a_buds4_status_gives_its_balance_and_three_switches_and_no_level() {
    let payload = captured();
    let settings = settings_of(StatusLayout::BUDS4, &payload[..BUDS4_PAYLOAD_BYTES]);
    assert_eq!(settings.noise, Some(NoiseMode::Anc));
    assert_eq!(settings.noise_cycle, Some(Sides::of_nibbles(0x9a)));
    assert_eq!(settings.ambient_level, None);
    assert_eq!(settings.anc_level, None);
    assert_eq!(settings.balance, Some(16));
    assert_eq!(
        reported(&settings),
        [
            (NOISE_WITH_ONE_EARBUD, false),
            (ADJUST_SOUND_TO_FIT, true),
            (IN_EAR_CALLS, true),
        ]
    );
}

#[test]
fn a_byte_another_model_reads_changes_nothing_on_a_model_that_does_not() {
    let layouts = [
        (StatusLayout::BUDS2, vec![10, 21, 24, 26, 34, 35]),
        (StatusLayout::BUDS2_PRO, vec![10, 21, 23, 24, 34, 37]),
        (StatusLayout::BUDS_FE, vec![10, 21, 23, 24, 25, 26, 28, 34]),
        (StatusLayout::BUDS3_PRO, vec![10, 21, 23, 34, 46, 49, 50]),
        (StatusLayout::BUDS4, vec![23, 24, 26, 46, 52]),
    ];
    for (layout, not_read) in layouts {
        let payload = sample(PAYLOAD_BYTES, &[(0, 13)]);
        let as_sent = settings_of(layout, &payload);
        for at in not_read {
            let mut changed = payload.clone();
            changed[at] = 1;
            assert_eq!(settings_of(layout, &changed), as_sent, "byte {at}");
        }
    }
}
