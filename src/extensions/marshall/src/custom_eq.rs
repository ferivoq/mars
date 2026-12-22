pub(super) const BANDS: usize = 5;
pub(super) const HIGHEST: u8 = 10;
const LONG_BYTES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Band {
    Bass,
    Low,
    Mid,
    Upper,
    Treble,
}

impl Band {
    pub(super) const ALL: [Band; BANDS] =
        [Band::Bass, Band::Low, Band::Mid, Band::Upper, Band::Treble];

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Band::Bass => "eq_band_1",
            Band::Low => "eq_band_2",
            Band::Mid => "eq_band_3",
            Band::Upper => "eq_band_4",
            Band::Treble => "eq_band_5",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Band::Bass => "160 Hz",
            Band::Low => "400 Hz",
            Band::Mid => "1 kHz",
            Band::Upper => "2.5 kHz",
            Band::Treble => "6.25 kHz",
        }
    }

    #[must_use]
    pub(super) fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub(super) fn from_word(word: &str) -> Option<Band> {
        let mut bands = Band::ALL.into_iter();
        bands.find(|band| band.word() == word)
    }
}

#[must_use]
pub(super) fn read(value: &[u8]) -> Option<[u8; BANDS]> {
    if value.len() != BANDS && value.len() != LONG_BYTES {
        return None;
    }
    let bands: [u8; BANDS] = value.get(..BANDS)?.try_into().ok()?;
    let in_range = bands.iter().all(|level| *level <= HIGHEST);
    in_range.then_some(bands)
}

#[must_use]
pub(super) fn with_band(mut bands: [u8; BANDS], band: Band, level: u8) -> [u8; BANDS] {
    bands[band.index()] = level;
    bands
}

#[must_use]
pub(super) fn legal(written: &[u8]) -> bool {
    written.len() == BANDS && read(written).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_levels_are_read_from_five_or_eight_bytes() {
        assert_eq!(read(&[0, 2, 5, 8, 10]), Some([0, 2, 5, 8, 10]));
        assert_eq!(read(&[0, 2, 5, 8, 10, 0, 0, 0]), Some([0, 2, 5, 8, 10]));
    }

    #[test]
    fn another_length_or_a_level_past_ten_is_not_read() {
        assert_eq!(read(&[]), None);
        assert_eq!(read(&[1, 2, 3, 4]), None);
        assert_eq!(read(&[1, 2, 3, 4, 5, 6]), None);
        assert_eq!(read(&[1, 2, 3, 4, 11]), None);
        assert_eq!(read(&[1, 0xff, 0xff, 0xff, 5]), None);
    }

    #[test]
    fn one_band_changes_and_the_other_four_stay() {
        let held = [0, 2, 5, 8, 10];
        assert_eq!(with_band(held, Band::Bass, 7), [7, 2, 5, 8, 10]);
        assert_eq!(with_band(held, Band::Mid, 0), [0, 2, 0, 8, 10]);
        assert_eq!(with_band(held, Band::Treble, 1), [0, 2, 5, 8, 1]);
    }

    #[test]
    fn only_five_bytes_in_range_are_written() {
        assert!(legal(&[0, 2, 5, 8, 10]));
        assert!(!legal(&[0, 2, 5, 8, 10, 0, 0, 0]));
        assert!(!legal(&[0, 2, 5, 8, 11]));
        assert!(!legal(&[0, 2, 5, 8]));
        assert!(!legal(&[]));
    }

    #[test]
    fn each_band_has_its_own_word_and_place() {
        for (at, band) in Band::ALL.into_iter().enumerate() {
            assert_eq!(band.index(), at);
            assert_eq!(Band::from_word(band.word()), Some(band));
            assert!(!band.name().is_empty());
        }
        assert_eq!(Band::from_word("eq_band_6"), None);
    }
}
