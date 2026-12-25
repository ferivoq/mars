use super::FileChange;
use super::FileState;
use super::shown_text::shown;
use super::shown_text::shown_lines;
use super::snapshot::LINK_MODE;
use super::snapshot::Snapshot;
use super::snapshot::differing_paths;
use crate::aur::pinned::BUILD_SCRIPT;
use crate::aur::pinned::MOST_FILES;
use crate::aur::pinned::SOURCE_INFO;
use crate::aur::pinned::file_rank;
use crate::aur::repository::Blob;
use crate::aur::repository::Repository;
use crate::aur::repository::RepositoryError;
use crate::aur::repository::TreeEntry;

const MOST_LINES: usize = 600;
const PLAIN_MODE: &str = "100644";
const EXECUTABLE_MODE: &str = "100755";
const SUBMODULE_MODE: &str = "160000";
const NO_LINE_END_MARK: char = '\\';

enum Shown {
    Text(Vec<u8>),
    Note(String),
}

struct Showing<'a> {
    repository: &'a Repository,
    scripts: Vec<&'a [u8]>,
}

pub(super) fn changed_files(
    repository: &Repository,
    old: &Snapshot,
    new: &Snapshot,
) -> Result<Vec<FileChange>, RepositoryError> {
    let mut scripts: Vec<&[u8]> = vec![BUILD_SCRIPT.as_bytes()];
    scripts.extend(old.install_scripts());
    scripts.extend(new.install_scripts());
    let showing = Showing {
        repository,
        scripts,
    };
    let paths = differing_paths(&old.tree, &new.tree).into_iter();
    showing.files(paths.collect(), |path| {
        match (old.tree.get(path), new.tree.get(path)) {
            (Some(old), Some(new)) => Ok((FileState::Changed, showing.changed(path, old, new)?)),
            (Some(old), None) => Ok((FileState::Removed, showing.whole(path, old, '-')?)),
            (None, Some(new)) => Ok((FileState::Added, showing.whole(path, new, '+')?)),
            (None, None) => Ok((FileState::Changed, Vec::new())),
        }
    })
}

pub(super) fn whole_files(
    repository: &Repository,
    new: &Snapshot,
) -> Result<Vec<FileChange>, RepositoryError> {
    let mut scripts: Vec<&[u8]> = vec![BUILD_SCRIPT.as_bytes()];
    scripts.extend(new.install_scripts());
    let showing = Showing {
        repository,
        scripts,
    };
    let paths = new.tree.keys().map(Vec::as_slice);
    showing.files(paths.collect(), |path| {
        let lines = match new.tree.get(path) {
            Some(entry) => showing.whole(path, entry, '+')?,
            None => Vec::new(),
        };
        Ok((FileState::Whole, lines))
    })
}

impl Showing<'_> {
    fn files(
        &self,
        mut paths: Vec<&[u8]>,
        lines_of: impl Fn(&[u8]) -> Result<(FileState, Vec<String>), RepositoryError>,
    ) -> Result<Vec<FileChange>, RepositoryError> {
        paths.retain(|path| *path != SOURCE_INFO.as_bytes());
        paths.sort_by_key(|path| (!self.scripts.contains(path), file_rank(&shown(path)), *path));
        let mut files = Vec::new();
        for path in paths.iter().copied().take(MOST_FILES) {
            let (state, mut lines) = lines_of(path)?;
            let cut = lines.len().saturating_sub(MOST_LINES);
            lines.truncate(MOST_LINES);
            files.push(FileChange {
                name: shown(path),
                lines,
                cut,
                state,
            });
        }
        if let Some(left @ 1..) = paths.len().checked_sub(MOST_FILES) {
            files.push(FileChange {
                name: format!("{left} more files"),
                lines: vec![format!("@@ {left} more files, not shown here @@")],
                cut: 0,
                state: FileState::Changed,
            });
        }
        Ok(files)
    }

    fn changed(
        &self,
        path: &[u8],
        old: &TreeEntry,
        new: &TreeEntry,
    ) -> Result<Vec<String>, RepositoryError> {
        let mut lines = Vec::new();
        if old.mode != new.mode {
            let (was, is) = (kind_of(&old.mode), kind_of(&new.mode));
            lines.push(format!("@@ was {was}, is {is} @@"));
        }
        if old.object == new.object {
            return Ok(lines);
        }
        let (old_text, new_text) = (self.content(path, old)?, self.content(path, new)?);
        if let (Shown::Text(_), Shown::Text(_)) = (&old_text, &new_text) {
            let diff = self.repository.diff_lines(&old.object, &new.object)?;
            lines.extend(
                shown_lines(&diff)
                    .into_iter()
                    .filter(|line| !line.starts_with(NO_LINE_END_MARK)),
            );
            return Ok(lines);
        }
        lines.extend(signed(old_text, '-'));
        lines.extend(signed(new_text, '+'));
        Ok(lines)
    }

    fn whole(
        &self,
        path: &[u8],
        entry: &TreeEntry,
        sign: char,
    ) -> Result<Vec<String>, RepositoryError> {
        let mut lines = Vec::new();
        if entry.mode != PLAIN_MODE {
            lines.push(format!("@@ {} @@", kind_of(&entry.mode)));
        }
        lines.extend(signed(self.content(path, entry)?, sign));
        Ok(lines)
    }

    fn content(&self, path: &[u8], entry: &TreeEntry) -> Result<Shown, RepositoryError> {
        let note = |text: String| Ok(Shown::Note(text));
        if entry.mode == SUBMODULE_MODE {
            return note(format!("commit {} of another repository", entry.object));
        }
        match self.repository.blob(&entry.object)? {
            Blob::Missing => Err(RepositoryError::NoText(entry.object.clone())),
            Blob::TooLarge(bytes) => note(format!("too large to show, {bytes} bytes")),
            Blob::Content(content) if content.contains(&0) && !self.scripts.contains(&path) => {
                note(format!("not text, {} bytes", content.len()))
            }
            Blob::Content(content) => Ok(Shown::Text(content)),
        }
    }
}

fn signed(shown: Shown, sign: char) -> Vec<String> {
    match shown {
        Shown::Text(content) => shown_lines(&content)
            .into_iter()
            .map(|line| format!("{sign}{line}"))
            .collect(),
        Shown::Note(note) => vec![format!("{sign}({note})")],
    }
}

fn kind_of(mode: &str) -> String {
    match mode {
        PLAIN_MODE => "a plain file".to_string(),
        EXECUTABLE_MODE => "a program".to_string(),
        LINK_MODE => "a link to another file".to_string(),
        SUBMODULE_MODE => "another repository".to_string(),
        other => format!("a file of mode {other}"),
    }
}
