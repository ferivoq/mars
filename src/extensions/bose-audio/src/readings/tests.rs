use super::*;
use crate::captures;

const CONFIG_BYTES: usize = 47;
const WORK_PROMPT: u8 = 0x0b;

fn read(captured: &[&str]) -> Readings {
    let mut readings = Readings::default();
    for hex in captured {
        for frame in captures::frames_in(hex) {
            readings.take(frame.address, &frame.payload);
        }
    }
    readings
}

fn config(index: u8, prompt: u8, editable: bool, configured: bool, name: &str) -> Vec<u8> {
    let mut config = vec![0; CONFIG_BYTES];
    config[..5].copy_from_slice(&[index, 0, prompt, u8::from(editable), u8::from(configured)]);
    config[6..6 + name.len()].copy_from_slice(name.as_bytes());
    config
}

#[test]
fn headphones_report_one_battery_level_in_either_captured_form() {
    assert_eq!(read(&[captures::QC45_BATTERY]).battery.single, Some(100));
    assert_eq!(read(&[captures::QC35_BATTERY]).battery.single, Some(70));
    assert_eq!(
        Battery::of(&[0x50, 0xff, 0xff, 0x00]).and_then(|battery| battery.single),
        Some(80)
    );
    assert_eq!(Battery::of(&[0xff]), None);
    assert_eq!(Battery::of(&[]), None);
}

#[test]
fn earbuds_report_each_bud_and_the_case_by_component_id() {
    let battery = read(&[captures::ULTRA2_EARBUDS_BATTERY]).battery;
    let levels = Battery {
        single: None,
        left: Some(60),
        right: Some(60),
        case: Some(80),
    };
    assert_eq!(battery, levels);
    let no_case = Battery::of(&[0x3c, 0xff, 0xff, 0x01, 0xff, 0xff, 0xff, 0x03]);
    assert_eq!(no_case.and_then(|battery| battery.case), None);
}

#[test]
fn the_captured_mode_table_offers_quiet_and_aware_and_no_empty_slot() {
    let readings = read(&[captures::QC45_MODE_TABLE]);
    assert_eq!(readings.mode, Some(1));
    let names: Vec<(u8, &str)> = readings
        .slots
        .iter()
        .map(|slot| (slot.index, slot.name.as_str()))
        .collect();
    assert_eq!(names, [(0, "Quiet"), (1, "Aware")]);
}

#[test]
fn a_configured_slot_is_offered_under_its_name_or_its_spoken_prompt() {
    let named = Slot::offered(&config(2, 0, true, true, "Commute"));
    assert_eq!(named.map(|slot| slot.name), Some("Commute".to_string()));
    let spoken = Slot::offered(&config(3, WORK_PROMPT, true, true, ""));
    assert_eq!(spoken.map(|slot| slot.name), Some("Work".to_string()));
    assert_eq!(
        Slot::offered(&config(3, WORK_PROMPT, true, false, "")),
        None
    );
    assert_eq!(Slot::offered(&config(2, 0, true, true, "")), None);
    assert_eq!(Slot::offered(&[2, 0, 0, 1, 1]), None);
}

#[test]
fn a_noise_cancelling_reading_counts_its_level_down_from_the_step() {
    let ultra2 = read(&[captures::ULTRA2_CNC]).cnc.expect("a reading");
    assert_eq!((ultra2.most(), ultra2.level()), (Some(10), Some(10)));
    assert!(ultra2.on && !ultra2.switchable);
    let nc700 = read(&[captures::NC700_CNC_OFF]).cnc.expect("a reading");
    assert_eq!(nc700.level(), Some(6));
    assert!(!nc700.on && nc700.switchable);
    assert_eq!(Cnc::of(&[0x0b, 0x0c, 0x00]).and_then(Cnc::level), None);
}

#[test]
fn the_qc35_mask_says_which_noise_values_it_accepts() {
    let anr = read(&[captures::QC35_ANR]).anr.expect("a reading");
    assert_eq!(anr.value, 1);
    let accepted: Vec<u8> = (0..8).filter(|value| anr.accepts(*value)).collect();
    assert_eq!(accepted, [0, 1, 3]);
}

#[test]
fn the_captured_equalizer_reads_as_three_signed_bands() {
    let readings = read(&[captures::ULTRA2_EQ]);
    let levels = Band::ALL.map(|band| readings.band(band).map(|level| level.current));
    assert_eq!(levels, [Some(0), Some(-2), Some(-6)]);
    assert!(readings.eq.iter().all(|level| level.centred()));
    let lopsided = BandLevel::all_in(&[0xf6, 0x05, 0x00, 0x00]).expect("one band");
    assert!(!lopsided[0].centred());
    assert_eq!(BandLevel::all_in(&[0xf6, 0x0a, 0x00]), None);
}

#[test]
fn multipoint_can_be_switched_only_when_the_device_says_it_can_be_turned_off() {
    let of = |hex: &str| read(&[hex]).multipoint.expect("a reading");
    let on = of(captures::ULTRA2_MULTIPOINT_ON);
    assert!(on.on && on.switchable);
    let off = of(captures::ULTRA2_MULTIPOINT_OFF);
    assert!(!off.on && off.switchable);
    let fixed = of(captures::NC700_MULTIPOINT);
    assert!(fixed.on && !fixed.switchable);
}

#[test]
fn a_shortcut_offers_the_actions_its_masks_allow() {
    let offered = |hex: &str| {
        let shortcut = read(&[hex]).shortcut.expect("a reading");
        let actions: Vec<u8> = (0..32).filter(|action| shortcut.offers(*action)).collect();
        (shortcut.button, shortcut.event, shortcut.action, actions)
    };
    assert_eq!(
        offered(captures::NC700_SHORTCUT),
        (0x80, 5, 3, vec![3, 13, 16])
    );
    assert_eq!(
        offered(captures::ULTRA2_SHORTCUT),
        (0x80, 9, 14, vec![1, 14, 16, 19])
    );
    assert_eq!(
        offered(captures::QC35_SHORTCUT),
        (0x10, 4, 1, vec![0, 1, 2])
    );
}

#[test]
fn voice_prompts_read_their_switch_language_and_language_mask() {
    let qc35 = read(&[captures::QC35_PROMPTS]).prompts.expect("a reading");
    assert!(qc35.toggleable && qc35.on);
    assert_eq!(qc35.language, 1);
    let spoken: Vec<u8> = (0..32).filter(|id| qc35.speaks(*id)).collect();
    assert_eq!(spoken, [1, 2, 3, 4, 6, 8, 15, 16]);
    let ultra2 = read(&[captures::ULTRA2_PROMPTS])
        .prompts
        .expect("a reading");
    assert!(!ultra2.toggleable && !ultra2.on);
    assert_eq!(ultra2.languages, 0x0000_8102);
}

#[test]
fn the_rest_of_the_captured_settings_read_as_the_sources_say() {
    let readings = read(&[
        captures::ULTRA2_FIRMWARE,
        captures::SELF_VOICE_MEDIUM,
        captures::NC700_AUTO_OFF,
    ]);
    assert_eq!(readings.firmware.as_deref(), Some("8.2.20+g34cf029"));
    assert_eq!(readings.self_voice, Some(2));
    assert_eq!(readings.auto_off, Some(180));
    assert_eq!(settings::minutes(&[0xa0, 0x05]), Some(1440));
    assert_eq!(settings::text(&[0x00, 0x01]), None);
}
