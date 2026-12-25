use mars_ext_accessory::choices::Choice;

pub(super) const TONES: &[Choice<u8>] = &[
    Choice::new(1, "marshall", "Marshall"),
    Choice::new(2, "push", "Push"),
    Choice::new(0, "voice", "Voice"),
];

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::pick;

    #[test]
    fn the_three_tones_measured_on_a_speaker_have_their_bytes() {
        let measured = [(0, "voice"), (1, "marshall"), (2, "push")];
        for (wire, key) in measured {
            assert_eq!(pick::view(TONES, wire)["chosen"], key);
            assert!(pick::legal(TONES, &[wire]));
        }
    }

    #[test]
    fn a_tone_nobody_knows_is_no_pick_and_is_never_written() {
        let view = pick::view(TONES, 7);
        assert_eq!(view["chosen"], Value::Null);
        assert_eq!(view["options"].as_array().map(Vec::len), Some(3));
        assert!(!pick::legal(TONES, &[7]));
        assert!(!pick::legal(TONES, &[3]));
    }
}
