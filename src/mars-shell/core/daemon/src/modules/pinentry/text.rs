use crate::util::shown_text::one_line;

#[must_use]
pub(super) fn label(text: &str, longest: usize) -> Option<String> {
    one_line(&without_mnemonics(text), longest)
}

fn without_mnemonics(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter != '_' {
            plain.push(letter);
        } else if let Some(marked) = letters.next() {
            plain.push(marked);
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mnemonic_marks_leave_labels() {
        assert_eq!(label("_", 40), None);
        assert_eq!(label("_OK", 40).as_deref(), Some("OK"));
        assert_eq!(label("Save _as", 40).as_deref(), Some("Save as"));
        assert_eq!(label("snake__case", 40).as_deref(), Some("snake_case"));
    }
}
