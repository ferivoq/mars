use std::collections::HashSet;
use std::io;
use std::path::Path;

use serde::Serialize;
use tokio::fs;

use super::learn_block::{Block, INDENT, Sample, Usage, uncommented};
use crate::mailbox::CmdError;
use crate::util;

const COMMENT: char = '#';
const ALIASES: &str = "zsh";
const ALIASES_EXTENSION: &str = "zsh";
const KEYS_TAG: &str = "learn-keys:";
const KEYS_GAP: &str = "  ";
const KEYS_JOINED_BY: char = '+';
const GROUPS: [&str; 6] = [
    "Files",
    "Apps and updates",
    "This computer",
    "Phone and dictation",
    "When the screen stays dark",
    "For scripts",
];

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Learned {
    pub groups: Vec<Group>,
    pub keys: Vec<TerminalKey>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(super) struct Group {
    name: String,
    commands: Vec<Command>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Command {
    name: String,
    summary: String,
    search: String,
    runs: String,
    usages: Vec<Usage>,
    sample: Sample,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(super) struct TerminalKey {
    caps: Vec<String>,
    does: String,
}

impl Learned {
    #[must_use]
    pub(super) fn typed(&self, name: &str, usage: usize) -> Option<String> {
        self.groups
            .iter()
            .flat_map(|group| &group.commands)
            .find(|command| command.name == name)
            .and_then(|command| command.usages.get(usage))
            .map(Usage::typed)
    }
}

impl TerminalKey {
    fn all_in(text: &str) -> Vec<TerminalKey> {
        text.lines()
            .map(uncommented)
            .skip_while(|line| line.trim() != KEYS_TAG)
            .skip(1)
            .map_while(|line| line.strip_prefix(INDENT)?.trim().split_once(KEYS_GAP))
            .map(|(keys, does)| TerminalKey {
                caps: keys.split(KEYS_JOINED_BY).map(String::from).collect(),
                does: does.trim().to_string(),
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Alias<'a> {
    name: &'a str,
    runs: &'a str,
}

impl<'a> Alias<'a> {
    fn of(line: &'a str) -> Option<Alias<'a>> {
        let (name, value) = line.trim().strip_prefix("alias ")?.split_once('=')?;
        let quoted = ['\'', '"']
            .into_iter()
            .find_map(|quote| value.strip_prefix(quote)?.split(quote).next());
        let runs = quoted.or_else(|| value.split_whitespace().next())?;
        Some(Alias {
            name: name.trim(),
            runs,
        })
    }

    fn program(&self) -> &'a str {
        self.runs.split_whitespace().next().unwrap_or_default()
    }
}

struct TextFile {
    name: String,
    text: String,
}

struct Found<'a> {
    group: &'a str,
    command: Command,
}

impl<'a> Found<'a> {
    fn of(names: &[&str], runs: &str, block: &Block<'a>) -> Found<'a> {
        let usages = block.usages(names);
        let sample = block.sample.clone().unwrap_or_else(|| Sample {
            command: usages[0].line.clone(),
            ..Sample::default()
        });
        Found {
            group: block.group,
            command: Command {
                name: names[0].to_string(),
                summary: block.summary.to_string(),
                search: block.search.to_string(),
                runs: block.runs.unwrap_or(runs).to_string(),
                usages,
                sample,
            },
        }
    }
}

pub(super) async fn read() -> Result<Learned, CmdError> {
    read_files()
        .await
        .map_err(|error| CmdError::new("failed", format!("commands: {error}")))
}

async fn read_files() -> io::Result<Learned> {
    let alias_folder = mars_prefix::share().join(ALIASES);
    let script_folder = mars_prefix::scripts();
    let (alias_files, scripts) = tokio::join!(
        texts_in(&alias_folder, Some(ALIASES_EXTENSION)),
        texts_in(&script_folder, None)
    );
    let aliases: String = alias_files?
        .into_iter()
        .map(|file| file.text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(learned(&aliases, &scripts?, |program| {
        util::which(program).is_some()
    }))
}

async fn texts_in(folder: &Path, extension: Option<&str>) -> io::Result<Vec<TextFile>> {
    let mut entries = match fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error),
    };
    let mut files = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        let wanted =
            extension.is_none_or(|wanted| path.extension().is_some_and(|found| found == wanted));
        if !wanted || !fs::metadata(&path).await.is_ok_and(|meta| meta.is_file()) {
            continue;
        }
        let Ok(text) = String::from_utf8(fs::read(&path).await?) else {
            continue;
        };
        files.push(TextFile {
            name: entry.file_name().to_string_lossy().into_owned(),
            text,
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

struct Tagged<'a> {
    script: &'a str,
    block: Block<'a>,
}

fn learned(aliases: &str, scripts: &[TextFile], installed: impl Fn(&str) -> bool) -> Learned {
    let tagged: Vec<Tagged> = scripts
        .iter()
        .filter_map(|script| {
            Some(Tagged {
                script: &script.name,
                block: Block::first_in(&script.text)?,
            })
        })
        .collect();
    let AliasFiles { mut found, covered } = AliasFiles::read(aliases, &tagged, installed);
    let uncovered = tagged
        .iter()
        .filter(|tagged| !tagged.block.unlisted && !covered.contains(tagged.script));
    found.extend(uncovered.map(|tagged| Found::of(&[tagged.script], "", &tagged.block)));
    Learned {
        groups: grouped(found),
        keys: TerminalKey::all_in(aliases),
    }
}

#[derive(Default)]
struct AliasFiles<'a> {
    found: Vec<Found<'a>>,
    covered: HashSet<&'a str>,
}

impl<'a> AliasFiles<'a> {
    fn read(text: &'a str, scripts: &[Tagged<'a>], installed: impl Fn(&str) -> bool) -> Self {
        let aliases: Vec<Alias> = text.lines().filter_map(Alias::of).collect();
        let mut files = AliasFiles::default();
        let mut above: Option<Block> = None;
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            if let Some(block) = Block::starting_at(line, lines.clone()) {
                above = files.keep_unless_a_program(block, &installed);
            } else if let Some(alias) = Alias::of(line) {
                files.add(alias, above.take(), &aliases, scripts);
            } else if !line.starts_with(COMMENT) {
                above = None;
            }
        }
        files
    }

    fn keep_unless_a_program(
        &mut self,
        block: Block<'a>,
        installed: impl Fn(&str) -> bool,
    ) -> Option<Block<'a>> {
        let Some(program) = block.program else {
            return Some(block);
        };
        if installed(program) && !block.unlisted {
            self.found.push(Found::of(&[program], "", &block));
        }
        None
    }

    fn add(
        &mut self,
        alias: Alias<'a>,
        above: Option<Block<'a>>,
        aliases: &[Alias<'a>],
        scripts: &[Tagged<'a>],
    ) {
        let program = alias.program();
        if let Some(Tagged { script, block }) = scripts.iter().find(|each| each.script == program) {
            self.covered.insert(script);
            if !block.unlisted {
                let others = aliases.iter().filter(|other| other.program() == *script);
                let names: Vec<&str> = [alias.name, script]
                    .into_iter()
                    .chain(others.map(|other| other.name))
                    .collect();
                self.found.push(Found::of(&names, script, block));
            }
        } else if let Some(block) = above.filter(|block| !block.unlisted) {
            self.found
                .push(Found::of(&[alias.name], alias.runs, &block));
        }
    }
}

fn grouped(found: Vec<Found>) -> Vec<Group> {
    let mut groups: Vec<Group> = GROUPS
        .iter()
        .map(|name| Group {
            name: (*name).to_string(),
            commands: Vec::new(),
        })
        .collect();
    for Found { group, command } in found {
        match groups.iter_mut().find(|known| known.name == group) {
            Some(known) => known.commands.push(command),
            None => groups.push(Group {
                name: group.to_string(),
                commands: vec![command],
            }),
        }
    }
    groups.retain(|group| !group.commands.is_empty());
    groups
}

#[cfg(test)]
mod tests;
