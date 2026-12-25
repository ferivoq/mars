use mars_ext_accessory::choices::Choice;

pub(super) const OFF: u8 = 0;
pub(super) const CANCELLING: u8 = 1;
pub(super) const TRANSPARENCY: u8 = 2;
pub(super) const HIGHEST_LEVEL: u8 = 100;

pub(super) const MODES: &[Choice<u8>] = &[
    Choice::new(CANCELLING, "anc", "Noise cancellation"),
    Choice::new(TRANSPARENCY, "transparency", "Transparency"),
    Choice::new(OFF, "off", "Off"),
];

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::pick;

    #[test]
    fn the_three_modes_have_the_bytes_of_the_vendor_table() {
        let named = [(0, "off"), (1, "anc"), (2, "transparency")];
        for (wire, key) in named {
            assert_eq!(pick::view(MODES, wire)["chosen"], key);
            assert!(pick::legal(MODES, &[wire]));
        }
    }

    #[test]
    fn a_fourth_mode_is_no_pick_and_is_never_written() {
        assert_eq!(pick::view(MODES, 3)["chosen"], Value::Null);
        assert!(!pick::legal(MODES, &[3]));
    }

    #[test]
    fn a_level_runs_from_zero_to_a_hundred() {
        assert_eq!(pick::level(&[55], HIGHEST_LEVEL), Some(55));
        assert_eq!(pick::level(&[100], HIGHEST_LEVEL), Some(100));
        assert_eq!(pick::level(&[101], HIGHEST_LEVEL), None);
        assert_eq!(pick::level(&[0xff], HIGHEST_LEVEL), None);
    }
}
