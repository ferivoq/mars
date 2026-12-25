use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closeness {
    Whole,
    Start,
    LaterWord,
}

#[must_use]
pub fn closeness(plain_name: &str, plain_query: &str) -> Option<Closeness> {
    if let Some(rest) = plain_name.strip_prefix(plain_query) {
        return Some(if rest.is_empty() {
            Closeness::Whole
        } else {
            Closeness::Start
        });
    }
    plain_name
        .match_indices(' ')
        .any(|(space, _)| plain_name[space + 1..].starts_with(plain_query))
        .then_some(Closeness::LaterWord)
}

#[must_use]
pub fn closest<'name>(
    plain_names: impl IntoIterator<Item = &'name String>,
    plain_query: &str,
) -> Option<Closeness> {
    plain_names
        .into_iter()
        .filter_map(|name| closeness(name, plain_query))
        .min()
}

#[must_use]
pub fn plain_name(name: &str) -> String {
    let letters: String = name
        .nfkd()
        .filter(|letter| !is_combining_mark(*letter) && !matches!(letter, '\'' | '’' | '.'))
        .map(|letter| {
            if letter.is_alphanumeric() {
                letter
            } else {
                ' '
            }
        })
        .flat_map(char::to_lowercase)
        .collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_drop_accents_case_and_punctuation() {
        assert_eq!(plain_name("São Paulo"), "sao paulo");
        assert_eq!(plain_name("St. John's"), "st johns");
        assert_eq!(
            plain_name("America/Port-au-Prince"),
            "america port au prince"
        );
    }

    #[test]
    fn a_whole_name_is_closer_than_its_start_and_its_start_than_a_later_word() {
        assert_eq!(closeness("new york", "new york"), Some(Closeness::Whole));
        assert_eq!(closeness("new york", "new"), Some(Closeness::Start));
        assert_eq!(closeness("new york", "york"), Some(Closeness::LaterWord));
        assert_eq!(closeness("new york", "ork"), None);
        assert!(Closeness::Whole < Closeness::Start && Closeness::Start < Closeness::LaterWord);
    }
}
