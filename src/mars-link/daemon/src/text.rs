pub(crate) fn clipped(text: &str, most_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(most_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::clipped;

    #[test]
    fn clipping_drops_control_characters_and_trims() {
        assert_eq!(clipped("  Al\u{0}ice\n ", 10), "Alice");
        assert_eq!(clipped("Charlie", 4), "Char");
    }
}
