use jiff::civil::Weekday;

const NAMES: [(Weekday, &str); 7] = [
    (Weekday::Monday, "monday"),
    (Weekday::Tuesday, "tuesday"),
    (Weekday::Wednesday, "wednesday"),
    (Weekday::Thursday, "thursday"),
    (Weekday::Friday, "friday"),
    (Weekday::Saturday, "saturday"),
    (Weekday::Sunday, "sunday"),
];

#[must_use]
pub(super) fn name_of(wanted: Weekday) -> &'static str {
    NAMES
        .iter()
        .find_map(|(day, name)| (*day == wanted).then_some(*name))
        .expect("every weekday has a name in the table")
}

#[must_use]
pub(super) fn weekday_called(wanted: &str) -> Option<Weekday> {
    NAMES
        .iter()
        .find_map(|(day, name)| (*name == wanted).then_some(*day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weekday_is_found_again_by_its_name() {
        assert_eq!(name_of(Weekday::Saturday), "saturday");
        assert_eq!(weekday_called("saturday"), Some(Weekday::Saturday));
        assert_eq!(weekday_called("someday"), None);
    }
}
