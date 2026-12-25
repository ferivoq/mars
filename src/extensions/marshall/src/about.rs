use std::str;

const LONGEST: usize = 64;

#[must_use]
pub(super) fn text(value: &[u8]) -> Option<String> {
    let text = str::from_utf8(value).ok()?;
    let text = text.trim_matches(|letter: char| letter == '\0' || letter.is_whitespace());
    let shown = !text.is_empty() && text.len() <= LONGEST && !text.contains(char::is_control);
    shown.then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_its_text_without_the_padding_around_it() {
        assert_eq!(text(b"1.2.3"), Some("1.2.3".to_string()));
        assert_eq!(text(b" EMBERTON II\0\0"), Some("EMBERTON II".to_string()));
    }

    #[test]
    fn nothing_readable_is_no_line() {
        assert_eq!(text(b""), None);
        assert_eq!(text(b"\0\0"), None);
        assert_eq!(text(&[0xff, 0xfe]), None);
        assert_eq!(text(b"1.2\n3"), None);
        assert_eq!(text(&[b'a'; 65]), None);
    }
}
