use std::collections::BTreeSet;
use std::ops::RangeInclusive;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Showing {
    These(BTreeSet<usize>),
    LeaveAll,
}

pub(super) fn to_show(answer: &str, listed: usize) -> Option<Showing> {
    match answer.trim().to_lowercase().as_str() {
        "" | "n" | "none" => Some(Showing::These(BTreeSet::new())),
        "a" | "all" => Some(Showing::These((1..=listed).collect())),
        "q" | "quit" => Some(Showing::LeaveAll),
        numbers => numbers_in(numbers, listed).map(Showing::These),
    }
}

pub(super) fn to_update(answer: &str, listed: usize) -> Option<BTreeSet<usize>> {
    match answer.trim().to_lowercase().as_str() {
        "" | "y" | "yes" => Some((1..=listed).collect()),
        "n" | "no" | "q" | "quit" => Some(BTreeSet::new()),
        numbers => {
            let left_out = numbers_in(numbers, listed)?;
            Some((1..=listed).filter(|n| !left_out.contains(n)).collect())
        }
    }
}

fn numbers_in(answer: &str, listed: usize) -> Option<BTreeSet<usize>> {
    let mut numbers = BTreeSet::new();
    for word in answer
        .split([' ', '\t', ','])
        .filter(|word| !word.is_empty())
    {
        let range = range_of(word)?;
        let is_listed = *range.start() >= 1 && *range.end() <= listed && !range.is_empty();
        if !is_listed {
            return None;
        }
        numbers.extend(range);
    }
    (!numbers.is_empty()).then_some(numbers)
}

fn range_of(word: &str) -> Option<RangeInclusive<usize>> {
    let (first, last) = word.split_once('-').unwrap_or((word, word));
    Some(number(first)?..=number(last)?)
}

fn number(digits: &str) -> Option<usize> {
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn these(numbers: &[usize]) -> Showing {
        Showing::These(numbers.iter().copied().collect())
    }

    fn updated(numbers: &[usize]) -> BTreeSet<usize> {
        numbers.iter().copied().collect()
    }

    #[test]
    fn enter_shows_nothing_and_goes_on() {
        for answer in ["\n", "", "n\n", "N", "none"] {
            assert_eq!(to_show(answer, 3), Some(these(&[])), "{answer:?}");
        }
    }

    #[test]
    fn numbers_and_ranges_show_those() {
        assert_eq!(to_show("1 3\n", 3), Some(these(&[1, 3])));
        assert_eq!(to_show("1-2", 3), Some(these(&[1, 2])));
        assert_eq!(to_show("3, 1-2 2", 3), Some(these(&[1, 2, 3])));
        assert_eq!(to_show("A", 3), Some(these(&[1, 2, 3])));
    }

    #[test]
    fn q_leaves_all_at_either_question() {
        assert_eq!(to_show("q", 3), Some(Showing::LeaveAll));
        assert_eq!(to_update("q", 3), Some(updated(&[])));
    }

    #[test]
    fn an_answer_that_is_not_understood_is_no_answer() {
        for answer in [
            "maybe",
            "0",
            "4",
            "2-1",
            "1-4",
            "1-",
            "-1",
            "+1",
            "1 x",
            "1.",
            ",",
            "99999999999999999999999",
            "\u{fffd}",
            "\u{1b}[A",
        ] {
            assert_eq!(to_show(answer, 3), None, "{answer:?}");
            assert_eq!(to_update(answer, 3), None, "{answer:?}");
        }
        assert_eq!(to_show("y", 3), None);
        assert_eq!(to_update("a", 3), None);
    }

    #[test]
    fn numbers_at_the_update_question_are_left_out() {
        assert_eq!(to_update("\n", 3), Some(updated(&[1, 2, 3])));
        assert_eq!(to_update("Y", 3), Some(updated(&[1, 2, 3])));
        assert_eq!(to_update("n", 3), Some(updated(&[])));
        assert_eq!(to_update("2", 3), Some(updated(&[1, 3])));
        assert_eq!(to_update("1-3", 3), Some(updated(&[])));
    }
}
