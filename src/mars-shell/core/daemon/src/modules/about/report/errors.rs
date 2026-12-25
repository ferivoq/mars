use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use mars_redaction::{Redaction, cut};
use serde_json::Value;

use super::places;
use crate::util::sysfs;

const READ_WITHIN_SECONDS: &str = "5";
const STOPPED_AT_THE_LIMIT: i32 = 124;
const MOST_ENTRIES: &str = "--lines=20000";
const MOST_KINDS_READ: usize = 400;
const MOST_KINDS_SHOWN: usize = 25;
const MOST_CHARS: usize = 200;
const JOURNALS: [&str; 2] = ["var/log/journal", "run/log/journal"];
const SYSTEM_JOURNAL: &str = "system.journal";
const VARIES: &str = "#";

#[derive(Debug, Default)]
pub(super) struct Errors {
    kinds: Vec<Kind>,
    by_shape: HashMap<(String, String), usize>,
}

#[derive(Debug, PartialEq, Eq)]
struct Kind {
    source: String,
    message: String,
    times: usize,
}

#[must_use]
pub(super) fn since_start() -> Option<Errors> {
    let mut journal = Command::new("timeout")
        .args([READ_WITHIN_SECONDS, "journalctl"])
        .args(["--boot=0", "--priority=err", "--reverse", MOST_ENTRIES])
        .args(["--output=json", "--all", "--no-pager", "--quiet"])
        .arg("--output-fields=MESSAGE,SYSLOG_IDENTIFIER,_COMM")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|error| log::info!("about: reading the errors since the start: {error}"))
        .ok()?;
    let mut errors = Errors::default();
    if let Some(output) = journal.stdout.take() {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            errors.add(&line);
        }
    }
    let ended = journal
        .wait()
        .inspect_err(|error| log::info!("about: waiting for journalctl: {error}"))
        .ok()?;
    let was_read = ended.success() || ended.code() == Some(STOPPED_AT_THE_LIMIT);
    if !was_read {
        log::info!("about: journalctl ended with {ended}");
    }
    was_read.then_some(errors)
}

#[must_use]
pub(super) fn sees_whole_log(root: &Path) -> bool {
    JOURNALS
        .iter()
        .flat_map(|journals| sysfs::sorted_entries(&root.join(journals)))
        .any(|machine| File::open(machine.join(SYSTEM_JOURNAL)).is_ok())
}

impl Errors {
    fn add(&mut self, entry: &str) {
        let Some((source, message)) = said_in(entry) else {
            return;
        };
        let shape = (source, shape_of(&message));
        if let Some(at) = self.by_shape.get(&shape) {
            self.kinds[*at].times += 1;
        } else if self.kinds.len() < MOST_KINDS_READ {
            self.kinds.push(Kind {
                source: shape.0.clone(),
                message,
                times: 1,
            });
            self.by_shape.insert(shape, self.kinds.len() - 1);
        }
    }

    #[must_use]
    pub(super) fn lines(&self, redaction: &Redaction) -> Vec<String> {
        let shown = &self.kinds[..self.kinds.len().min(MOST_KINDS_SHOWN)];
        let digits = shown
            .iter()
            .map(|kind| kind.times.to_string().len())
            .max()
            .unwrap_or_default();
        let mut lines: Vec<String> = shown
            .iter()
            .map(|kind| {
                let said = redaction.redact(&format!("{}: {}", kind.source, kind.message));
                let said = cut(&places::shortened(&said), MOST_CHARS);
                format!("{:>digits$}×  {said}", kind.times)
            })
            .collect();
        if self.kinds.len() > shown.len() {
            lines.push(format!(
                "and {} older kinds",
                self.kinds.len() - shown.len()
            ));
        }
        lines
    }
}

fn said_in(entry: &str) -> Option<(String, String)> {
    let entry: Value = serde_json::from_str(entry).ok()?;
    let message = text_of(&entry["MESSAGE"])?;
    let message = message
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let source = text_of(&entry["SYSLOG_IDENTIFIER"])
        .or_else(|| text_of(&entry["_COMM"]))
        .unwrap_or_else(|| "unknown".to_string());
    let printable = message
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    Some((source, printable))
}

fn text_of(field: &Value) -> Option<String> {
    match field {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) if parts.iter().all(Value::is_u64) => {
            let bytes: Vec<u8> = parts
                .iter()
                .filter_map(|byte| u8::try_from(byte.as_u64()?).ok())
                .collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        Value::Array(parts) => parts.iter().find_map(text_of),
        _ => None,
    }
}

fn shape_of(message: &str) -> String {
    let words: Vec<&str> = message
        .split_whitespace()
        .map(|word| {
            if word.bytes().any(|byte| byte.is_ascii_digit()) {
                VARIES
            } else {
                word
            }
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests;
