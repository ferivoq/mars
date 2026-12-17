use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use mars_core_proto::Kind;
use thiserror::Error;
use toml_edit::{DocumentMut, Item, TableLike};

use crate::modules::bar::Run;
use crate::util::xdg;

pub(super) const FILE: &str = "manifest.toml";
const EXTENSIONS: &str = "extensions";
const HOME_PREFIX: &str = "~/";
pub(super) const EXTENSION_NAMESPACE: &str = "ext.";
const QML: &str = ".qml";

#[derive(Debug, Error)]
pub(super) enum ManifestError {
    #[error("{}: {source}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("{} isn't TOML: {source}", path.display())]
    Broken {
        path: PathBuf,
        source: toml_edit::TomlError,
    },
    #[error("{}: {why}", path.display())]
    Invalid { path: PathBuf, why: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wake {
    Triggers,
    WhileOn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BarFile {
    pub file: PathBuf,
    pub run: Run,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Manifest {
    pub id: String,
    pub name: String,
    pub wake: Wake,
    pub triggers: Vec<PathBuf>,
    pub topics: BTreeMap<String, Kind>,
    pub commands: BTreeSet<String>,
    pub uses: BTreeSet<String>,
    pub bar: Option<BarFile>,
    pub panel: Option<PathBuf>,
}

impl Manifest {
    #[must_use]
    pub(super) fn topic(&self, name: &str) -> String {
        format!("{EXTENSION_NAMESPACE}{}.{name}", self.id)
    }

    #[must_use]
    pub(super) fn surface(&self) -> String {
        format!("{EXTENSION_NAMESPACE}{}", self.id)
    }
}

#[must_use]
pub(super) fn folder() -> PathBuf {
    mars_prefix::share().join(EXTENSIONS)
}

pub(super) fn read_installed(folder: &Path) -> Vec<Manifest> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            log::warn!("reading {}: {error}", folder.display());
            return Vec::new();
        }
    };
    let mut installed: Vec<Manifest> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            match read(&entry.path().join(FILE), &id) {
                Ok(manifest) => Some(manifest),
                Err(error) => {
                    log::warn!("extension {id} left out: {error}");
                    None
                }
            }
        })
        .collect();
    installed.sort_by(|a, b| a.id.cmp(&b.id));
    installed
}

pub(super) fn read(path: &Path, id: &str) -> Result<Manifest, ManifestError> {
    let text = fs::read_to_string(path).map_err(|source| ManifestError::Unreadable {
        path: path.to_path_buf(),
        source,
    })?;
    let document: DocumentMut = text.parse().map_err(|source| ManifestError::Broken {
        path: path.to_path_buf(),
        source,
    })?;
    let folder = path.parent().unwrap_or(Path::new("/"));
    parse(&document, id, folder).map_err(|why| ManifestError::Invalid {
        path: path.to_path_buf(),
        why,
    })
}

fn parse(document: &DocumentMut, id: &str, folder: &Path) -> Result<Manifest, String> {
    if !is_name(id, '-') {
        return Err(format!("{id:?} is no extension id (a-z, 0-9 and -)"));
    }
    let wake = match document.get("wake").and_then(Item::as_str) {
        Some("triggers") => Wake::Triggers,
        Some("while-on") => Wake::WhileOn,
        other => {
            return Err(format!(
                "wake is {other:?}, not \"triggers\" or \"while-on\""
            ));
        }
    };
    let triggers = trigger_paths(document)?;
    if wake == Wake::Triggers && triggers.is_empty() {
        return Err("wakes on triggers but names none".into());
    }
    Ok(Manifest {
        id: id.to_string(),
        name: document
            .get("name")
            .and_then(Item::as_str)
            .unwrap_or(id)
            .to_string(),
        wake,
        triggers,
        topics: topics(table_like(document.get("topics"), "topics")?)?,
        commands: own_commands(document)?,
        uses: used_commands(table_like(document.get("uses"), "uses")?)?,
        bar: bar_file(document.get("bar"), folder)?,
        panel: document
            .get("panel")
            .map(|panel| qml_file(panel.get("file"), "panel.file", folder))
            .transpose()?,
    })
}

fn bar_file(bar: Option<&Item>, folder: &Path) -> Result<Option<BarFile>, String> {
    let Some(bar) = bar else {
        return Ok(None);
    };
    let word = bar.get("run").and_then(Item::as_str);
    let Some(run) = word.and_then(Run::from_word) else {
        return Err(format!("bar.run is {word:?}, not \"start\" or \"end\""));
    };
    Ok(Some(BarFile {
        file: qml_file(bar.get("item"), "bar.item", folder)?,
        run,
    }))
}

fn qml_file(name: Option<&Item>, field: &str, folder: &Path) -> Result<PathBuf, String> {
    let name = name.and_then(Item::as_str).unwrap_or_default();
    let stem = name.strip_suffix(QML).unwrap_or_default();
    let plain = stem.starts_with(|first: char| first.is_ascii_alphabetic())
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !plain {
        return Err(format!(
            "{field} is {name:?}, not a .qml file in the manifest's folder (A-Z, a-z, 0-9, _ and -)"
        ));
    }
    Ok(folder.join(name))
}

fn trigger_paths(document: &DocumentMut) -> Result<Vec<PathBuf>, String> {
    let Some(triggers) = document.get("trigger") else {
        return Ok(Vec::new());
    };
    trigger_tables(triggers)?
        .into_iter()
        .map(|trigger| {
            let path = trigger
                .get("path")
                .and_then(Item::as_str)
                .ok_or("a trigger has no path")?;
            watched_path(path)
        })
        .collect()
}

fn trigger_tables(triggers: &Item) -> Result<Vec<&dyn TableLike>, String> {
    const NOT_TABLES: &str = "trigger must be a list of tables";
    if let Some(tables) = triggers.as_array_of_tables() {
        return Ok(tables.iter().map(|table| table as &dyn TableLike).collect());
    }
    triggers
        .as_array()
        .ok_or(NOT_TABLES)?
        .iter()
        .map(|value| {
            value
                .as_inline_table()
                .map(|table| table as &dyn TableLike)
                .ok_or_else(|| NOT_TABLES.to_string())
        })
        .collect()
}

fn watched_path(path: &str) -> Result<PathBuf, String> {
    if let Some(below_home) = path.strip_prefix(HOME_PREFIX) {
        return Ok(xdg::home().join(below_home));
    }
    if Path::new(path).is_absolute() {
        return Ok(PathBuf::from(path));
    }
    Err(format!(
        "trigger path {path:?} is neither ~/... nor absolute"
    ))
}

fn table_like<'item>(
    item: Option<&'item Item>,
    field: &str,
) -> Result<Option<&'item dyn TableLike>, String> {
    item.map(|item| {
        item.as_table_like()
            .ok_or_else(|| format!("{field} must be a table"))
    })
    .transpose()
}

fn topics(table: Option<&dyn TableLike>) -> Result<BTreeMap<String, Kind>, String> {
    let Some(table) = table else {
        return Ok(BTreeMap::new());
    };
    table
        .iter()
        .map(|(name, kind)| {
            if !is_name(name, '_') {
                return Err(format!("topic {name:?} is no name (a-z, 0-9 and _)"));
            }
            let kind = match kind.as_str() {
                Some("state") => Kind::State,
                Some("list") => Kind::List,
                other => return Err(format!("topic {name} is {other:?}, not state or list")),
            };
            Ok((name.to_string(), kind))
        })
        .collect()
}

fn own_commands(document: &DocumentMut) -> Result<BTreeSet<String>, String> {
    let names = strings(document.get("commands"), "commands")?;
    if let Some(bad) = names.iter().find(|name| !is_name(name, '_')) {
        return Err(format!("command {bad:?} is no name (a-z, 0-9 and _)"));
    }
    Ok(names)
}

fn used_commands(uses: Option<&dyn TableLike>) -> Result<BTreeSet<String>, String> {
    let names = strings(uses.and_then(|uses| uses.get("commands")), "uses.commands")?;
    if let Some(bad) = names
        .iter()
        .find(|name| name.starts_with(EXTENSION_NAMESPACE) || !name.contains('.'))
    {
        return Err(format!("{bad:?} is no core command an extension may use"));
    }
    Ok(names)
}

fn strings(item: Option<&Item>, field: &str) -> Result<BTreeSet<String>, String> {
    let Some(item) = item else {
        return Ok(BTreeSet::new());
    };
    let array = item
        .as_array()
        .ok_or_else(|| format!("{field} must be a list of names"))?;
    array
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{field} must be a list of names"))
        })
        .collect()
}

fn is_name(text: &str, separator: char) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == separator)
}
