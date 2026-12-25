const LE_NAME_ENDING: &str = " [LE]";

#[must_use]
pub fn without_le_ending(name: &str) -> &str {
    match name.strip_suffix(LE_NAME_ENDING) {
        Some(kept) if !kept.is_empty() => kept,
        _ => name,
    }
}
