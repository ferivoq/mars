use std::borrow::Cow;

use serde_json::Value;
use serde_json::json;

use crate::aur::FileChange;
use crate::aur::FileState;

const MOST_LINE_CHARACTERS: usize = 400;
const MOST_FILE_LINES: usize = 300;
const MOST_UPDATE_BYTES: usize = 256 * 1024;
const MOST_PLAN_BYTES: usize = 4 * 1024 * 1024;
const BYTES_AROUND_A_LINE: usize = 3;

pub(super) struct SentFiles {
    bytes_left: usize,
}

impl SentFiles {
    #[must_use]
    pub(super) fn of_one_update_among(updates: usize) -> SentFiles {
        SentFiles {
            bytes_left: MOST_UPDATE_BYTES.min(MOST_PLAN_BYTES / updates.max(1)),
        }
    }

    pub(super) fn files_json(&mut self, files: &[FileChange]) -> Vec<Value> {
        files.iter().map(|file| self.file_json(file)).collect()
    }

    fn file_json(&mut self, file: &FileChange) -> Value {
        let mut lines: Vec<Cow<'_, str>> = Vec::new();
        for line in file.lines.iter().take(MOST_FILE_LINES) {
            let line = shortened(line);
            let bytes = line.len() + BYTES_AROUND_A_LINE;
            let Some(left) = self.bytes_left.checked_sub(bytes) else {
                break;
            };
            self.bytes_left = left;
            lines.push(line);
        }
        let state = match file.state {
            FileState::Added => "added",
            FileState::Changed => "changed",
            FileState::Removed => "removed",
            FileState::Whole => "whole",
        };
        let cut = file.cut + file.lines.len() - lines.len();
        json!({"name": file.name, "state": state, "lines": lines, "cut": cut})
    }
}

fn shortened(line: &str) -> Cow<'_, str> {
    let Some((end, _)) = line.char_indices().nth(MOST_LINE_CHARACTERS) else {
        return Cow::Borrowed(line);
    };
    let (shown, rest) = line.split_at(end);
    let more = rest.chars().count();
    let characters = if more == 1 { "character" } else { "characters" };
    Cow::Owned(format!("{shown}… ({more} more {characters})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(lines: Vec<String>, cut: usize) -> FileChange {
        FileChange {
            name: "PKGBUILD".to_string(),
            lines,
            cut,
            state: FileState::Changed,
        }
    }

    #[test]
    fn a_long_line_says_how_much_of_it_is_left_out() {
        let long = format!("+{}", "é".repeat(MOST_LINE_CHARACTERS + 9));
        let sent = SentFiles::of_one_update_among(1).files_json(&[file(vec![long], 0)]);
        let line = sent[0]["lines"][0].as_str().unwrap();
        assert!(line.ends_with("é… (10 more characters)"), "{line}");
        assert_eq!(sent[0]["cut"], 0);
    }

    #[test]
    fn lines_past_the_most_are_counted_as_cut() {
        let lines = vec!["+a".to_string(); MOST_FILE_LINES + 5];
        let sent = SentFiles::of_one_update_among(1).files_json(&[file(lines, 7)]);
        assert_eq!(sent[0]["lines"].as_array().unwrap().len(), MOST_FILE_LINES);
        assert_eq!(sent[0]["cut"], 12);
    }

    #[test]
    fn files_past_an_updates_share_of_the_plan_are_named_and_counted_only() {
        let line = "+".repeat(MOST_LINE_CHARACTERS);
        let files = vec![file(vec![line; MOST_FILE_LINES], 0); 5];
        let sent = SentFiles::of_one_update_among(1).files_json(&files);
        let last = sent.last().unwrap();
        assert_eq!(last["name"], "PKGBUILD");
        assert_eq!(last["lines"], json!([]));
        assert_eq!(last["cut"], MOST_FILE_LINES);
        let text = serde_json::to_string(&sent).unwrap();
        assert!(text.len() < MOST_UPDATE_BYTES + MOST_UPDATE_BYTES / 8);
    }
}
