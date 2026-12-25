const CUT_MARK: char = '…';

#[must_use]
pub fn cut(line: &str, most_chars: usize) -> String {
    match line.char_indices().nth(most_chars) {
        Some((end, _)) => format!("{}{CUT_MARK}", &line[..end]),
        None => line.to_owned(),
    }
}

pub fn most_that_fit<T>(count: usize, made_of: impl Fn(usize) -> Option<T>) -> Option<T> {
    if count == 0 {
        return None;
    }
    let mut best = made_of(1)?;
    let (mut low, mut high) = (2, count);
    while low <= high {
        let middle = low + (high - low) / 2;
        match made_of(middle) {
            Some(made) => {
                best = made;
                low = middle + 1;
            }
            None => high = middle - 1,
        }
    }
    Some(best)
}
