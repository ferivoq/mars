use std::ops::RangeInclusive;

use crate::util::file_uri;

pub const GLYPH_CALL: &str = "\u{F03F2}";
pub const PHONE_DIGITS: RangeInclusive<usize> = 10..=15;
const MOST_DIALED: usize = 80;
const MOST_TONES: usize = 32;
const FEWEST_TYPED_DIGITS: usize = 3;
const FEWEST_GROUPED_DIGITS: usize = 7;
const LINK_SCHEMES: [&str; 2] = ["tel:", "callto:"];
const SEPARATORS: [char; 6] = [' ', '-', '.', '(', ')', '/'];
const DIALED_SIGNS: [char; 4] = ['*', '#', ',', ';'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneNumber {
    pub number: String,
    pub shown: String,
}

#[must_use]
pub fn parse(text: &str) -> Option<PhoneNumber> {
    let text = text.trim();
    match link_body(text) {
        Some(body) => parse_link(&body),
        None => parse_typed(text),
    }
}

#[must_use]
pub fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

#[must_use]
pub fn tones_valid(tones: &str) -> bool {
    !tones.is_empty()
        && tones.len() <= MOST_TONES
        && tones
            .chars()
            .all(|tone| matches!(tone, '0'..='9' | '*' | '#' | 'A'..='D'))
}

#[must_use]
pub fn has_phone_length(text: &str) -> bool {
    PHONE_DIGITS.contains(&digits(text).len())
}

#[must_use]
pub fn parse_bare(text: &str) -> Option<PhoneNumber> {
    let text = text.trim();
    if let Some(body) = link_body(text) {
        return parse_link(&body);
    }
    if text.contains(['.', '/']) {
        return None;
    }
    let found = parse_typed(text)?;
    let plain = !found.number.contains(DIALED_SIGNS);
    let count = digits(&found.number).len();
    let long_enough = if found.number.starts_with('+') {
        count >= FEWEST_GROUPED_DIGITS && count <= *PHONE_DIGITS.end()
    } else {
        PHONE_DIGITS.contains(&count)
    };
    (plain && long_enough).then_some(found)
}

fn link_body(text: &str) -> Option<String> {
    let scheme = LINK_SCHEMES.iter().find(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })?;
    let rest = text.get(scheme.len()..)?.trim_start_matches('/');
    let body = rest.split([';', '?']).next().unwrap_or_default();
    Some(file_uri::percent_decode_lossy(body))
}

fn parse_link(body: &str) -> Option<PhoneNumber> {
    let number = dialed(body)?;
    let shown = shown_of(&body.replace(['-', '.'], " "));
    Some(PhoneNumber { number, shown })
}

fn parse_typed(text: &str) -> Option<PhoneNumber> {
    let number = dialed(text)?;
    let count = digits(&number).len();
    let grouped = text.contains(SEPARATORS);
    let fewest = if grouped {
        FEWEST_GROUPED_DIGITS
    } else {
        FEWEST_TYPED_DIGITS
    };
    (count >= fewest).then(|| PhoneNumber {
        number,
        shown: shown_of(text),
    })
}

fn dialed(text: &str) -> Option<String> {
    let mut number = String::new();
    for (at, c) in text.trim().char_indices() {
        match c {
            '+' if at == 0 => number.push(c),
            c if c.is_ascii_digit() || DIALED_SIGNS.contains(&c) => number.push(c),
            c if SEPARATORS.contains(&c) || c.is_whitespace() => {}
            _ => return None,
        }
    }
    let has_digit = number.chars().any(|c| c.is_ascii_digit());
    (has_digit && number.len() <= MOST_DIALED).then_some(number)
}

fn shown_of(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Option<(String, String)> {
        parse(text).map(|p| (p.number, p.shown))
    }

    fn pair(number: &str, shown: &str) -> (String, String) {
        (number.to_string(), shown.to_string())
    }

    #[test]
    fn a_link_keeps_its_digits_and_shows_its_groups() {
        assert_eq!(
            number("tel:+1-555-0100"),
            Some(pair("+15550100", "+1 555 0100"))
        );
        assert_eq!(number("TEL:555.0100"), Some(pair("5550100", "555 0100")));
        assert_eq!(
            number("callto://+15550100"),
            Some(pair("+15550100", "+15550100"))
        );
        assert_eq!(
            number("tel:%2B1%20555%200100;phone-context=example.com"),
            Some(pair("+15550100", "+1 555 0100"))
        );
        assert_eq!(
            number("tel:5550100%3B1234"),
            Some(pair("5550100;1234", "5550100;1234"))
        );
        assert_eq!(number("tel:100"), Some(pair("100", "100")));
    }

    #[test]
    fn a_link_with_letters_or_no_digits_is_no_number() {
        assert_eq!(number("tel:1-800-FLOWERS"), None);
        assert_eq!(number("tel:"), None);
        assert_eq!(number("tel:+"), None);
    }

    #[test]
    fn typed_text_is_a_number_only_when_it_looks_like_one() {
        assert_eq!(
            number("  +1 (555)   010-0100 "),
            Some(pair("+15550100100", "+1 (555) 010-0100"))
        );
        assert_eq!(number("112"), Some(pair("112", "112")));
        assert_eq!(number("*121#"), Some(pair("*121#", "*121#")));
        assert_eq!(
            number("5550100,,1234"),
            Some(pair("5550100,,1234", "5550100,,1234"))
        );
        assert_eq!(
            number("+1 555 0100;1234"),
            Some(pair("+15550100;1234", "+1 555 0100;1234"))
        );
        assert_eq!(
            number("030/5550100"),
            Some(pair("0305550100", "030/5550100"))
        );
        assert_eq!(number("1/2"), None);
        assert_eq!(number(";"), None);
        assert_eq!(number("12"), None);
        assert_eq!(number("2-1"), None);
        assert_eq!(number("3.14"), None);
        assert_eq!(number("call bob"), None);
        assert_eq!(number("1+1"), None);
        assert_eq!(number(""), None);
    }

    #[test]
    fn a_number_longer_than_a_phone_dials_is_refused() {
        assert_eq!(
            number(&"5".repeat(MOST_DIALED)).map(|p| p.0.len()),
            Some(80)
        );
        assert_eq!(number(&"5".repeat(MOST_DIALED + 1)), None);
    }

    #[test]
    fn bare_text_is_a_number_only_in_a_phone_shape() {
        let bare = |text: &str| parse_bare(text).map(|p| p.number);
        assert_eq!(bare("555 010 0100"), Some("5550100100".into()));
        assert_eq!(bare("+1 555 0100"), Some("+15550100".into()));
        assert_eq!(bare("+44 20 5550 0100"), Some("+442055500100".into()));
        assert_eq!(bare("2026-12-22"), None);
        assert_eq!(bare("192.0.2.117"), None);
        assert_eq!(bare("555.010.0100"), None);
        assert_eq!(bare("5550100/5550123"), None);
        assert_eq!(bare("3.14159265358"), None);
        assert_eq!(bare("1000000"), None);
        assert_eq!(bare("1,000,000"), None);
        assert_eq!(bare("*121#"), None);
        assert_eq!(bare("5550100100,1234"), None);
        assert_eq!(bare("5550100100;1234"), None);
        assert_eq!(bare("tel:5550100"), Some("5550100".into()));
        assert_eq!(bare(&"5".repeat(16)), None);
    }

    #[test]
    fn only_keypad_tones_are_sent_and_at_most_32_at_a_time() {
        assert!(tones_valid("0123456789*#ABCD"));
        assert!(tones_valid(&"1".repeat(MOST_TONES)));
        assert!(!tones_valid(""));
        assert!(!tones_valid(&"1".repeat(MOST_TONES + 1)));
        assert!(!tones_valid("1a"));
        assert!(!tones_valid("1 2"));
    }

    #[test]
    fn a_phone_length_is_ten_to_fifteen_digits() {
        assert!(has_phone_length("+1 555 555 0100"));
        assert!(!has_phone_length("555 0100"));
        assert!(!has_phone_length(&"5".repeat(16)));
    }
}
