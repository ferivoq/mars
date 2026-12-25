use mars_ext_accessory::choices::Choice;

pub(super) const PLACEMENTS: &[Choice<u8>] = &[
    Choice::new(0, "edge_wall", "At the edge, by a wall"),
    Choice::new(1, "edge_corner", "At the edge, in a corner"),
    Choice::new(2, "edge_open", "At the edge, in the open"),
    Choice::new(3, "back_wall", "Set back, by a wall"),
    Choice::new(4, "back_corner", "Set back, in a corner"),
    Choice::new(5, "back_open", "Set back, in the open"),
];

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::pick;

    #[test]
    fn the_six_placements_are_bytes_zero_to_five_in_order() {
        for (wire, placement) in (0..).zip(PLACEMENTS) {
            assert_eq!(placement.wire, wire);
            assert_eq!(pick::view(PLACEMENTS, wire)["chosen"], placement.key);
            assert!(pick::legal(PLACEMENTS, &[wire]));
        }
        assert_eq!(PLACEMENTS.len(), 6);
    }

    #[test]
    fn a_seventh_placement_is_no_pick_and_is_never_written() {
        assert_eq!(pick::view(PLACEMENTS, 6)["chosen"], Value::Null);
        assert!(!pick::legal(PLACEMENTS, &[6]));
    }
}
