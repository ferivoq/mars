use super::*;

const SECOND_ROCK: [u8; 8] = [0xff, 3, 1, 0, 1, 0, 2, 7];

fn keys(equalizer: Equalizer) -> Vec<&'static str> {
    let offered = equalizer.presets.iter();
    let offered = offered.filter(|preset| equalizer.offers(preset));
    offered.map(|preset| preset.key).collect()
}

#[test]
fn the_first_scheme_is_three_bytes_with_a_flat_first_slot() {
    let first = Equalizer::read(&[0, 2, 7]).unwrap();
    assert_eq!(first.active, 0);
    assert_eq!(first.preset, 0);
    assert_eq!(first.slot_count, 3);
    assert!(!first.takes_a_preset());
    let third = Equalizer::read(&[2, 2, 7]).unwrap();
    assert_eq!(third.preset, 7);
    assert!(third.takes_a_preset());
    assert_eq!(keys(third)[1], "rock");
    assert_eq!(keys(third).last(), Some(&"custom"));
}

#[test]
fn the_first_scheme_is_never_another_length() {
    assert_eq!(Equalizer::read(&[]), None);
    assert_eq!(Equalizer::read(&[1]), None);
    assert_eq!(Equalizer::read(&[1, 2]), None);
    assert_eq!(Equalizer::read(&[1, 2, 3, 4]), None);
}

#[test]
fn a_first_byte_that_is_no_scheme_reads_as_nothing() {
    assert_eq!(Equalizer::read(&[3, 2, 7]), None);
    assert_eq!(Equalizer::read(&[0xfe, 3, 1, 0, 1, 0, 2, 7]), None);
}

#[test]
fn the_second_scheme_names_its_slots_its_list_and_whether_custom_is_there() {
    let held = Equalizer::read(&SECOND_ROCK).unwrap();
    assert_eq!(held.slot_count, 3);
    assert_eq!(held.active, 1);
    assert_eq!(held.preset, 2);
    assert!(held.takes_a_preset());
    assert!(held.offers_custom);
    assert_eq!(keys(held).len(), 8);
    let boosts = Equalizer::read(&[0xff, 2, 0, 1, 0, 5, 3]).unwrap();
    assert_eq!(boosts.slot_count, 2);
    assert_eq!(boosts.preset, 5);
    assert!(boosts.takes_a_preset());
    assert_eq!(
        keys(boosts),
        [
            "flat",
            "bass_boost",
            "mid_boost",
            "treble_boost",
            "mid_reduction"
        ]
    );
    assert!(boosts.has_slot(&SLOTS[1]));
    assert!(!boosts.has_slot(&SLOTS[2]));
}

#[test]
fn a_second_scheme_that_does_not_fit_reads_as_nothing() {
    assert_eq!(Equalizer::read(&[0xff]), None);
    assert_eq!(Equalizer::read(&[0xff, 3, 1, 0, 1, 0, 2]), None);
    assert_eq!(Equalizer::read(&[0xff, 3, 3, 0, 1, 0, 2, 7]), None);
    assert_eq!(Equalizer::read(&[0xff, 0, 0, 0, 1]), None);
    assert_eq!(Equalizer::read(&[0xff, 4, 0, 0, 1, 0, 0, 0, 0]), None);
    assert_eq!(Equalizer::read(&[0xff, 3, 1, 2, 1, 0, 2, 7]), None);
}

#[test]
fn a_preset_outside_the_list_is_held_as_it_is() {
    let held = Equalizer::read(&[1, 8, 0]).unwrap();
    assert_eq!(held.preset, 8);
    assert!(!held.is_custom());
    assert!(Equalizer::read(&[1, 1, 0]).unwrap().is_custom());
}

#[test]
fn a_slot_is_picked_with_two_bytes_and_a_preset_set_with_three() {
    assert_eq!(to_pick(2), [0, 2]);
    let held = Equalizer::read(&SECOND_ROCK).unwrap();
    assert_eq!(held.to_set(6), [1, 1, 6]);
}

#[test]
fn what_was_written_changes_the_value_heard_last() {
    assert_eq!(after(&[1, 2, 7], &[0, 2]), Some(vec![2, 2, 7]));
    assert_eq!(after(&[1, 2, 7], &[1, 1, 4]), Some(vec![1, 4, 7]));
    assert_eq!(after(&[1, 2, 7], &[1, 2, 4]), Some(vec![1, 2, 4]));
    assert_eq!(after(&[1, 2, 7], &[1, 0, 4]), None);
    let picked = after(&SECOND_ROCK, &[0, 2]).unwrap();
    assert_eq!(picked, [0xff, 3, 2, 0, 1, 0, 2, 7]);
    let set = after(&SECOND_ROCK, &[1, 0, 6]).unwrap();
    assert_eq!(set, [0xff, 3, 1, 0, 1, 6, 2, 7]);
    assert_eq!(after(&[9, 9, 9], &[0, 2]), None);
    assert_eq!(after(&SECOND_ROCK, &[2, 0]), None);
}

#[test]
fn only_the_two_commands_with_a_known_slot_and_preset_are_written() {
    for slot in 0..3 {
        assert!(legal(&[0, slot]));
        for preset in 0..=7 {
            assert!(legal(&[1, slot, preset]));
        }
        assert!(!legal(&[1, slot, 8]));
    }
    assert!(!legal(&[0, 3]));
    assert!(!legal(&[1, 3, 0]));
    assert!(!legal(&[2, 0]));
    assert!(!legal(&[0]));
    assert!(!legal(&[1, 0]));
    assert!(!legal(&[1, 0, 0, 0]));
    assert!(!legal(&[]));
}
