use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use crate::Kept;
use crate::PrivateWords;

const WITHOUT_SPACES: [RangeInclusive<char>; 7] = [
    '\u{e00}'..='\u{eff}',
    '\u{1000}'..='\u{109f}',
    '\u{1780}'..='\u{17ff}',
    '\u{3040}'..='\u{30ff}',
    '\u{3400}'..='\u{9fff}',
    '\u{ac00}'..='\u{d7af}',
    '\u{20000}'..='\u{323af}',
];

pub(crate) struct Words {
    words: Vec<Word>,
    kept: Kept,
}

#[derive(Debug, PartialEq, Eq)]
struct Word {
    text: String,
    placeholder: &'static str,
    case: Case,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Any,
    AsWritten,
}

impl Words {
    pub(crate) fn new(private: &PrivateWords, kept: Kept) -> Self {
        let mut words: Vec<Word> = [
            (&private.users, "<user>", Case::Any),
            (&private.full_names, "<name>", Case::Any),
            (&private.hosts, "<host>", Case::Any),
            (&private.wifi, "<wifi>", Case::AsWritten),
            (&private.devices, "<device>", Case::Any),
            (&private.serials, "<serial>", Case::Any),
        ]
        .into_iter()
        .flat_map(|(texts, placeholder, case)| words_of(texts, placeholder, case))
        .filter(|word| !is_kept(&word.text, kept.words))
        .collect();
        words.sort_by_key(|word| std::cmp::Reverse(word.text.len()));
        Self { words, kept }
    }

    pub(crate) fn replaced_in(&self, text: &str) -> String {
        self.words.iter().fold(text.to_owned(), |text, word| {
            word.replaced_in(&text, self.kept.joined)
        })
    }
}

fn words_of(
    texts: &BTreeSet<String>,
    placeholder: &'static str,
    case: Case,
) -> impl Iterator<Item = Word> {
    texts
        .iter()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(move |text| Word {
            text: text.to_owned(),
            placeholder,
            case,
        })
}

fn is_kept(word: &str, kept: &[&str]) -> bool {
    kept.iter().any(|kept| kept.eq_ignore_ascii_case(word))
}

impl Word {
    fn replaced_in(&self, text: &str, is_kept_joined: fn(&str) -> bool) -> String {
        let mut redacted = String::with_capacity(text.len());
        let mut copied_to = 0;
        let mut before = None;
        for (start, character) in text.char_indices() {
            let previous = before.replace(character);
            if start < copied_to || continues_word(Some(character), previous) {
                continue;
            }
            let Some(end) = self.end_at(text, start) else {
                continue;
            };
            let last = text[start..end].chars().next_back();
            let after = text[end..].chars().next();
            if continues_word(last, after) || is_inside_placeholder(text, start, end) {
                continue;
            }
            let joined = joins_word(previous) || joins_word(after);
            if joined && is_kept_joined(joined_token(text, start, end)) {
                continue;
            }
            redacted.push_str(&text[copied_to..start]);
            redacted.push_str(self.placeholder);
            copied_to = end;
        }
        redacted.push_str(&text[copied_to..]);
        redacted
    }

    fn end_at(&self, text: &str, start: usize) -> Option<usize> {
        let rest = &text[start..];
        if self.case == Case::AsWritten {
            return rest
                .starts_with(&self.text)
                .then(|| start + self.text.len());
        }
        let mut wanted = self.text.chars().flat_map(char::to_lowercase).peekable();
        for (at, character) in rest.char_indices() {
            if wanted.peek().is_none() {
                return Some(start + at);
            }
            for lower in character.to_lowercase() {
                if wanted.next() != Some(lower) {
                    return None;
                }
            }
        }
        wanted.peek().is_none().then_some(text.len())
    }
}

fn is_inside_placeholder(text: &str, start: usize, end: usize) -> bool {
    text[..start].ends_with('<') && text[end..].starts_with('>')
}

fn continues_word(edge: Option<char>, neighbour: Option<char>) -> bool {
    neighbour.is_some_and(char::is_alphanumeric)
        && ![edge, neighbour]
            .into_iter()
            .flatten()
            .any(is_written_without_spaces)
}

fn is_written_without_spaces(character: char) -> bool {
    WITHOUT_SPACES
        .iter()
        .any(|script| script.contains(&character))
}

fn joins_word(neighbour: Option<char>) -> bool {
    neighbour == Some('_')
}

fn in_token(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn joined_token(text: &str, start: usize, end: usize) -> &str {
    let from = text[..start]
        .char_indices()
        .rev()
        .take_while(|(_, character)| in_token(*character))
        .last()
        .map_or(start, |(at, _)| at);
    let to = text[end..]
        .char_indices()
        .find(|(_, character)| !in_token(*character))
        .map_or(text.len(), |(at, _)| end + at);
    &text[from..to]
}
