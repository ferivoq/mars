use serde_json::json;

use super::*;

const TABLE: &[Choice<u8>] = &[Choice::new(4, "four", "Four"), Choice::new(2, "two", "Two")];

#[test]
fn a_value_is_one_byte_and_nothing_else() {
    assert_eq!(sole(&[7]), Some(7));
    assert_eq!(sole(&[]), None);
    assert_eq!(sole(&[7, 7]), None);
}

#[test]
fn a_known_byte_is_the_pick_and_an_unknown_one_is_no_pick() {
    let options = json!([{"key": "four", "name": "Four"}, {"key": "two", "name": "Two"}]);
    assert_eq!(view(TABLE, 2), json!({"chosen": "two", "options": options}));
    assert_eq!(view(TABLE, 3), json!({"chosen": null, "options": options}));
}

#[test]
fn only_one_byte_of_the_table_is_written() {
    assert!(legal(TABLE, &[4]));
    assert!(legal(TABLE, &[2]));
    assert!(!legal(TABLE, &[3]));
    assert!(!legal(TABLE, &[]));
    assert!(!legal(TABLE, &[4, 2]));
}

#[test]
fn a_flag_is_zero_or_one() {
    assert_eq!(flag(&[0]), Some(false));
    assert_eq!(flag(&[1]), Some(true));
    assert_eq!(flag(&[2]), None);
    assert_eq!(flag(&[]), None);
    assert_eq!(flag(&[1, 0]), None);
}

#[test]
fn a_level_is_one_byte_up_to_its_highest() {
    assert_eq!(level(&[0], 100), Some(0));
    assert_eq!(level(&[100], 100), Some(100));
    assert_eq!(level(&[101], 100), None);
    assert_eq!(level(&[], 100), None);
    assert_eq!(level(&[1, 2], 100), None);
}
