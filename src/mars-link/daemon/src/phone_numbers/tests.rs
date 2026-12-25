use super::dialed_part;
use super::digits;
use super::same_number;

#[test]
fn digits_drop_everything_else() {
    assert_eq!(digits("+1 (555) 010-0001"), "15550100001");
    assert_eq!(digits("*#"), "");
}

#[test]
fn the_dialed_part_ends_at_the_first_pause() {
    assert_eq!(dialed_part("5550100,123"), "5550100");
    assert_eq!(dialed_part("5550100;9,1"), "5550100");
    assert_eq!(dialed_part("5550100"), "5550100");
    assert_eq!(dialed_part(",1"), "");
}

#[test]
fn a_country_code_still_matches() {
    assert!(same_number("+1 555 010 0001", "555-010-0001"));
    assert!(same_number("5550100001", "0015550100001"));
}

#[test]
fn a_trunk_zero_still_matches_the_number_with_its_country_code() {
    assert!(same_number("0655501001", "+31655501001"));
    assert!(same_number("0455501001", "+61455501001"));
    assert!(same_number("030555010", "+4930555010"));
    assert!(same_number("0655501001", "0031655501001"));
    assert!(!same_number("0655501001", "+31655501002"));
    assert!(!same_number("0555010", "555010"));
}

#[test]
fn pause_digits_are_left_out() {
    assert!(same_number("5550100001,,42#", "+15550100001"));
    assert!(same_number("5550100001;1", "5550100001"));
}

#[test]
fn seven_digits_match_on_their_tail() {
    assert!(same_number("5550100", "1 212 555 0100"));
    assert!(!same_number("5550100", "5550101"));
}

#[test]
fn short_numbers_must_be_equal() {
    assert!(same_number("911", "911"));
    assert!(!same_number("911", "1911"));
    assert!(!same_number("100", "5550100"));
}

#[test]
fn ten_digits_are_enough() {
    assert!(same_number("44 5550100001", "91 5550100001"));
    assert!(!same_number("5550100001", "5550100002"));
}

#[test]
fn empty_never_matches() {
    assert!(!same_number("", ""));
    assert!(!same_number("Private", "Private"));
    assert!(!same_number(",123", "123"));
}
