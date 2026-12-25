use std::collections::BTreeSet;

use super::build_script;
use crate::aur::pinned::BUILD_SCRIPT;
use crate::aur::pinned::INSTALL_SCRIPT_SUFFIX;
use crate::aur::pinned::SOURCE_INFO;
use crate::aur::repository::Blob;
use crate::aur::repository::Repository;
use crate::aur::repository::RepositoryError;
use crate::aur::repository::Tree;
use crate::aur::repository::TreeEntry;

pub(super) const LINK_MODE: &str = "120000";
const ATTRIBUTES: &[u8] = b".gitattributes";
const PATH_SEPARATOR: u8 = b'/';

pub(super) struct Snapshot {
    pub(super) tree: Tree,
    pub(super) build_script: Vec<u8>,
}

impl Snapshot {
    pub(super) fn at(repository: &Repository, commit: &str) -> Result<Snapshot, RepositoryError> {
        let tree = repository.tree(commit)?;
        let asked = format!("{commit}:{BUILD_SCRIPT}");
        match repository.blob(&asked)? {
            Blob::Content(build_script) => Ok(Snapshot { tree, build_script }),
            Blob::Missing | Blob::TooLarge(_) => Err(RepositoryError::NoText(asked)),
        }
    }

    #[must_use]
    pub(super) fn build_script_entry(&self) -> Option<&TreeEntry> {
        self.tree.get(BUILD_SCRIPT.as_bytes())
    }

    #[must_use]
    pub(super) fn changes_files_on_checkout(&self) -> bool {
        self.tree
            .keys()
            .any(|path| path.rsplit(|&byte| byte == PATH_SEPARATOR).next() == Some(ATTRIBUTES))
    }

    #[must_use]
    pub(super) fn install_scripts(&self) -> BTreeSet<&[u8]> {
        let named = self.named_install_scripts();
        self.tree
            .keys()
            .map(Vec::as_slice)
            .filter(|path| {
                path.ends_with(INSTALL_SCRIPT_SUFFIX.as_bytes())
                    || named.iter().any(|name| name.as_bytes() == *path)
            })
            .collect()
    }

    #[must_use]
    pub(super) fn named_install_scripts(&self) -> Vec<String> {
        build_script::named_install_scripts(&self.build_script)
    }

    #[must_use]
    pub(super) fn may_have_an_unknown_install_script(&self) -> bool {
        let is_named_unclearly = self.named_install_scripts().iter().any(|name| {
            !self.tree.contains_key(name.as_bytes()) && !build_script::ends_as_install_script(name)
        });
        let is_link = |path: &&[u8]| {
            self.tree
                .get(*path)
                .is_some_and(|entry| entry.mode == LINK_MODE)
        };
        is_named_unclearly || self.install_scripts().iter().any(is_link)
    }
}

#[must_use]
pub(super) fn differing_paths<'a>(old: &'a Tree, new: &'a Tree) -> BTreeSet<&'a [u8]> {
    old.keys()
        .chain(new.keys())
        .map(Vec::as_slice)
        .filter(|path| old.get(*path) != new.get(*path))
        .filter(|path| !only_source_info_text_differs(path, old, new))
        .collect()
}

fn only_source_info_text_differs(path: &[u8], old: &Tree, new: &Tree) -> bool {
    path == SOURCE_INFO.as_bytes()
        && old
            .get(path)
            .zip(new.get(path))
            .is_some_and(|(old, new)| old.mode == new.mode)
}
