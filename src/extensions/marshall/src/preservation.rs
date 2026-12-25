use mars_ext_accessory::choices::Choice;

const LEVEL_AT: usize = 2;

pub(super) const LEVELS: &[Choice<u8>] = &[
    Choice::new(0, "none", "None"),
    Choice::new(1, "standard", "Standard"),
    Choice::new(2, "medium", "Medium"),
    Choice::new(3, "max", "Max"),
];

#[must_use]
pub(super) fn level(value: &[u8]) -> Option<u8> {
    value.get(LEVEL_AT).copied()
}

#[must_use]
pub(super) fn with_level(value: &[u8], level: u8) -> Option<Vec<u8>> {
    let mut value = value.to_vec();
    *value.get_mut(LEVEL_AT)? = level;
    Some(value)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::pick;

    #[test]
    fn the_level_is_the_third_byte_of_three_or_more() {
        assert_eq!(level(&[9, 9, 2]), Some(2));
        assert_eq!(level(&[9, 9, 3, 9]), Some(3));
        assert_eq!(level(&[2, 2]), None);
        assert_eq!(level(&[2]), None);
        assert_eq!(level(&[]), None);
    }

    #[test]
    fn the_four_levels_are_bytes_zero_to_three() {
        let named = [(0, "none"), (1, "standard"), (2, "medium"), (3, "max")];
        for (wire, key) in named {
            assert_eq!(pick::view(LEVELS, wire)["chosen"], key);
            assert!(pick::legal(LEVELS, &[wire]));
        }
        assert_eq!(pick::view(LEVELS, 4)["chosen"], Value::Null);
        assert!(!pick::legal(LEVELS, &[4]));
        assert!(!pick::legal(LEVELS, &[0, 0, 1]));
    }

    #[test]
    fn a_written_level_replaces_the_third_byte_of_what_was_heard() {
        assert_eq!(with_level(&[7, 8, 0, 9], 3), Some(vec![7, 8, 3, 9]));
        assert_eq!(with_level(&[7, 8], 3), None);
    }
}
