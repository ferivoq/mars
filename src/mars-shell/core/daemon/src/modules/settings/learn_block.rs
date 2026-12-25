use serde::Serialize;

const TAG: &str = "learn:";
pub(super) const INDENT: &str = "  ";
const COLUMN_GAP: &str = "  ";
const SEARCH: &str = "search:";
const PROGRAM: &str = "program:";
const RUNS: &str = "runs:";
const UNLISTED: &str = "unlisted";
const SAMPLE: &str = "sample:";
const PRINTS: &str = "prints:";
const ENDS_IN: &str = "ends-in:";
const TINT_OPENS: char = '[';
const TINT_CLOSES: char = ']';

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Tint {
    Plain,
    Blue,
    Green,
    Dim,
}

impl Tint {
    fn named(name: &str) -> Option<Tint> {
        match name {
            "blue" => Some(Tint::Blue),
            "green" => Some(Tint::Green),
            "dim" => Some(Tint::Dim),
            _ => None,
        }
    }
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub(super) struct Span {
    pub text: String,
    pub tint: Tint,
}

#[derive(Serialize, Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Sample {
    pub command: String,
    pub prints: Vec<Vec<Span>>,
    pub ends_in: String,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    pub text: String,
    pub blank: bool,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(super) struct Usage {
    #[serde(rename = "usage")]
    pub line: String,
    pub pieces: Vec<Piece>,
    pub description: String,
}

impl Usage {
    fn of(line: &str) -> Usage {
        let (usage, description) = line.split_once(COLUMN_GAP).unwrap_or((line, ""));
        let usage = usage.trim_end();
        Usage {
            line: usage.to_string(),
            pieces: pieces(usage),
            description: description.trim().to_string(),
        }
    }

    #[must_use]
    pub(super) fn typed(&self) -> String {
        self.pieces
            .iter()
            .take_while(|piece| !piece.blank)
            .map(|piece| piece.text.as_str())
            .collect()
    }
}

pub(super) struct Block<'a> {
    pub group: &'a str,
    pub summary: &'a str,
    pub search: &'a str,
    pub program: Option<&'a str>,
    pub runs: Option<&'a str>,
    pub unlisted: bool,
    pub sample: Option<Sample>,
    lines: Vec<&'a str>,
}

impl<'a> Block<'a> {
    #[must_use]
    pub(super) fn first_in(text: &'a str) -> Option<Block<'a>> {
        let mut lines = text.lines().map(uncommented);
        let tag = lines.by_ref().find_map(Tag::of)?;
        Some(Block::under(&tag, lines))
    }

    #[must_use]
    pub(super) fn starting_at(line: &'a str, after: impl Iterator<Item = &'a str>) -> Option<Self> {
        let tag = Tag::of(line.strip_prefix('#')?)?;
        Some(Block::under(&tag, after.map(uncommented)))
    }

    fn under(tag: &Tag<'a>, after: impl Iterator<Item = &'a str>) -> Self {
        let mut block = Block {
            group: tag.group,
            summary: tag.summary,
            search: "",
            program: None,
            runs: None,
            unlisted: false,
            sample: None,
            lines: Vec::new(),
        };
        for line in after.take_while(|line| line.starts_with(INDENT) && !line.trim().is_empty()) {
            block.read(line.trim());
        }
        block
    }

    fn read(&mut self, line: &'a str) {
        if let Some(words) = line.strip_prefix(SEARCH) {
            self.search = words.trim();
        } else if let Some(name) = line.strip_prefix(PROGRAM) {
            self.program = Some(name.trim());
        } else if let Some(words) = line.strip_prefix(RUNS) {
            self.runs = Some(words.trim());
        } else if line == UNLISTED {
            self.unlisted = true;
        } else if let Some(command) = line.strip_prefix(SAMPLE) {
            self.sample.get_or_insert_default().command = command.trim().to_string();
        } else if let Some(printed) = line.strip_prefix(PRINTS) {
            let printed = printed.strip_prefix(' ').unwrap_or(printed);
            self.sample
                .get_or_insert_default()
                .prints
                .push(spans(printed));
        } else if let Some(folder) = line.strip_prefix(ENDS_IN) {
            self.sample.get_or_insert_default().ends_in = folder.trim().to_string();
        } else {
            self.lines.push(line);
        }
    }

    #[must_use]
    pub(super) fn usages(&self, names: &[&str]) -> Vec<Usage> {
        if self.lines.is_empty() {
            return names
                .first()
                .map(|name| Usage::of(name))
                .into_iter()
                .collect();
        }
        let mut usages: Vec<Usage> = Vec::new();
        for line in &self.lines {
            match usages.last_mut() {
                Some(last) if !names.iter().any(|name| starts_with_word(line, name)) => {
                    last.description = format!("{} {line}", last.description).trim().to_string();
                }
                _ => usages.push(Usage::of(line)),
            }
        }
        usages
    }
}

struct Tag<'a> {
    group: &'a str,
    summary: &'a str,
}

impl<'a> Tag<'a> {
    fn of(text: &'a str) -> Option<Tag<'a>> {
        let (group, summary) = text.trim().strip_prefix(TAG)?.split_once(':')?;
        Some(Tag {
            group: group.trim(),
            summary: summary.trim(),
        })
    }
}

pub(super) fn uncommented(line: &str) -> &str {
    line.strip_prefix('#').unwrap_or(line)
}

fn starts_with_word(text: &str, word: &str) -> bool {
    text.strip_prefix(word)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

fn is_blank(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|letter| letter.is_ascii_uppercase())
}

fn pieces(usage: &str) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    for word in usage.split_inclusive(' ') {
        let blank = is_blank(word.trim_end());
        match pieces.last_mut() {
            Some(last) if !last.blank && !blank => last.text.push_str(word),
            _ => pieces.push(Piece {
                text: if blank {
                    word.to_ascii_lowercase()
                } else {
                    word.to_string()
                },
                blank,
            }),
        }
    }
    pieces
}

fn spans(printed: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut plain = String::new();
    let mut rest = printed;
    while let Some(at) = rest.find(TINT_OPENS) {
        let (before, from) = rest.split_at(at);
        plain.push_str(before);
        if let Some(tinted) = Tinted::at_the_start_of(from) {
            keep_plain(&mut spans, &mut plain);
            spans.push(tinted.span);
            rest = tinted.after;
        } else {
            plain.push(TINT_OPENS);
            rest = &from[TINT_OPENS.len_utf8()..];
        }
    }
    plain.push_str(rest);
    keep_plain(&mut spans, &mut plain);
    spans
}

struct Tinted<'a> {
    span: Span,
    after: &'a str,
}

impl<'a> Tinted<'a> {
    fn at_the_start_of(text: &'a str) -> Option<Tinted<'a>> {
        let (inside, after) = text.strip_prefix(TINT_OPENS)?.split_once(TINT_CLOSES)?;
        let (name, words) = inside.split_once(' ')?;
        let span = Span {
            text: words.to_string(),
            tint: Tint::named(name)?,
        };
        Some(Tinted { span, after })
    }
}

fn keep_plain(spans: &mut Vec<Span>, plain: &mut String) {
    if !plain.is_empty() {
        spans.push(Span {
            text: std::mem::take(plain),
            tint: Tint::Plain,
        });
    }
}
