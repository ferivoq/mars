pub(super) const HIGHEST: u8 = 10;
const SHORT_BYTES: usize = 5;
const LONG_BYTES: usize = 8;
const UNUSED: u8 = 0xff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TwoBand {
    pub bass: u8,
    pub treble: u8,
}

impl TwoBand {
    #[must_use]
    pub(super) fn read(value: &[u8]) -> Option<TwoBand> {
        if value.len() != SHORT_BYTES && value.len() != LONG_BYTES {
            return None;
        }
        let &[bass, UNUSED, UNUSED, UNUSED, treble, ..] = value else {
            return None;
        };
        let in_range = bass <= HIGHEST && treble <= HIGHEST;
        in_range.then_some(TwoBand { bass, treble })
    }

    #[must_use]
    pub(super) fn written(self) -> [u8; LONG_BYTES] {
        [self.bass, UNUSED, UNUSED, UNUSED, self.treble, 0, 0, 0]
    }
}

#[must_use]
pub(super) fn legal(written: &[u8]) -> bool {
    TwoBand::read(written).is_some_and(|bands| bands.written() == written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_and_treble_are_the_first_and_fifth_byte_around_three_unused_ones() {
        let bands = TwoBand { bass: 3, treble: 9 };
        assert_eq!(TwoBand::read(&[3, 0xff, 0xff, 0xff, 9]), Some(bands));
        assert_eq!(
            TwoBand::read(&[3, 0xff, 0xff, 0xff, 9, 0, 0, 0]),
            Some(bands)
        );
        assert_eq!(
            TwoBand::read(&[3, 0xff, 0xff, 0xff, 9, 1, 2, 3]),
            Some(bands)
        );
    }

    #[test]
    fn five_real_bands_are_not_the_two_band_form() {
        assert_eq!(TwoBand::read(&[3, 5, 5, 5, 9]), None);
        assert_eq!(TwoBand::read(&[3, 0xff, 5, 0xff, 9, 0, 0, 0]), None);
    }

    #[test]
    fn another_length_or_a_level_past_ten_is_not_read() {
        assert_eq!(TwoBand::read(&[]), None);
        assert_eq!(TwoBand::read(&[3, 0xff, 0xff, 0xff]), None);
        assert_eq!(TwoBand::read(&[3, 0xff, 0xff, 0xff, 9, 0]), None);
        assert_eq!(TwoBand::read(&[11, 0xff, 0xff, 0xff, 9]), None);
        assert_eq!(TwoBand::read(&[3, 0xff, 0xff, 0xff, 11]), None);
        assert_eq!(TwoBand::read(&[3, 0xff, 0xff, 0xff, 0xff]), None);
    }

    #[test]
    fn both_bands_are_written_as_eight_bytes() {
        let bands = TwoBand {
            bass: 10,
            treble: 0,
        };
        assert_eq!(bands.written(), [10, 0xff, 0xff, 0xff, 0, 0, 0, 0]);
    }

    #[test]
    fn only_the_eight_byte_form_in_range_is_written() {
        assert!(legal(&[10, 0xff, 0xff, 0xff, 0, 0, 0, 0]));
        assert!(!legal(&[10, 0xff, 0xff, 0xff, 0]));
        assert!(!legal(&[10, 0xff, 0xff, 0xff, 0, 0, 0, 1]));
        assert!(!legal(&[11, 0xff, 0xff, 0xff, 0, 0, 0, 0]));
        assert!(!legal(&[5, 5, 5, 5, 5, 0, 0, 0]));
        assert!(!legal(&[]));
    }
}
