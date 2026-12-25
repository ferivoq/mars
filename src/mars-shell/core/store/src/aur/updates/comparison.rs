use mars_store_catalog::AurBuild;
use mars_store_catalog::aur_build_of;

use super::FileChange;
use super::ScriptChange;
use super::build_script;
use super::file_changes::changed_files;
use super::file_changes::whole_files;
use super::snapshot::Snapshot;
use super::snapshot::differing_paths;
use crate::aur::pinned::BUILD_SCRIPT;
use crate::aur::repository::Blob;
use crate::aur::repository::Repository;
use crate::aur::repository::RepositoryError;
use crate::aur::srcinfo;

const MOST_ORIGINS: usize = 40;

#[derive(Debug)]
pub(super) struct Comparison {
    pub(super) change: ScriptChange,
    pub(super) files: Vec<FileChange>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Origin<'a> {
    Commit(&'a str),
    Version(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BuiltHere<'a> {
    pub(super) base: &'a str,
    pub(super) origins: &'a [Origin<'a>],
}

pub(super) fn compared(
    repository: &Repository,
    commit: &str,
    installed: Option<BuiltHere<'_>>,
) -> Result<Comparison, RepositoryError> {
    let new = Snapshot::at(repository, commit)?;
    let origins = match installed {
        Some(installed) => origins_of(repository, commit, installed)?,
        None => None,
    };
    let Some(origins) = origins else {
        return cant_compare(repository, &new);
    };
    let mut worst: Option<(ScriptChange, Snapshot)> = None;
    for origin in &origins {
        let old = Snapshot::at(repository, origin)?;
        let change = change_between(&old, &new);
        if worst.as_ref().is_none_or(|(known, _)| change > *known) {
            worst = Some((change, old));
        }
    }
    let Some((change, from)) = worst else {
        return cant_compare(repository, &new);
    };
    if change.is_routine() && !is_what_it_says(repository, commit, &new)? {
        return cant_compare(repository, &new);
    }
    Ok(Comparison {
        change,
        files: changed_files(repository, &from, &new)?,
    })
}

pub(super) fn of_new_package(
    repository: &Repository,
    commit: &str,
) -> Result<Comparison, RepositoryError> {
    let new = Snapshot::at(repository, commit)?;
    let has_install_script =
        !new.named_install_scripts().is_empty() || !new.install_scripts().is_empty();
    Ok(Comparison {
        change: if has_install_script {
            ScriptChange::NewInstallScript
        } else {
            ScriptChange::NewPackage
        },
        files: whole_files(repository, &new)?,
    })
}

fn cant_compare(repository: &Repository, new: &Snapshot) -> Result<Comparison, RepositoryError> {
    Ok(Comparison {
        change: ScriptChange::Unknown,
        files: whole_files(repository, new)?,
    })
}

fn origins_of(
    repository: &Repository,
    commit: &str,
    installed: BuiltHere<'_>,
) -> Result<Option<Vec<String>>, RepositoryError> {
    let commits = repository.commits_oldest_first(commit)?;
    let mut origins: Vec<String> = Vec::new();
    let mut versions: Vec<&str> = Vec::new();
    for origin in installed.origins {
        match *origin {
            Origin::Commit(built) if commits.iter().any(|known| known == built) => {
                origins.push(built.to_string());
            }
            Origin::Commit(_) => return Ok(None),
            Origin::Version(version) => versions.push(version),
        }
    }
    if !versions.is_empty() {
        let is_complete =
            aur_build_of(installed.base) != AurBuild::Git && !repository.is_cut_short()?;
        let of_versions = if is_complete {
            commits_giving(repository, &commits, &versions)?
        } else {
            None
        };
        let Some(of_versions) = of_versions else {
            return Ok(None);
        };
        origins.extend(of_versions);
    }
    origins.sort();
    origins.dedup();
    Ok(Some(origins))
}

fn commits_giving(
    repository: &Repository,
    commits: &[String],
    wanted: &[&str],
) -> Result<Option<Vec<String>>, RepositoryError> {
    let mut giving = Vec::new();
    let mut found = vec![false; wanted.len()];
    let mut is_readable = true;
    let mut has_fixed_versions = true;
    repository.visit_scripts(commits, |scripts| {
        is_readable &= !matches!(scripts.source_info, Blob::TooLarge(_))
            && !matches!(scripts.build_script, Blob::TooLarge(_));
        let versions = [
            source_info_version(&scripts.source_info),
            build_script_version(&scripts.build_script),
        ];
        let mut gives_one = false;
        for (version, found) in wanted.iter().zip(&mut found) {
            if versions.iter().flatten().any(|written| written == version) {
                *found = true;
                gives_one = true;
            }
        }
        if gives_one {
            has_fixed_versions &= !works_out_its_version(&scripts.build_script);
            giving.push(scripts.commit.to_string());
        }
        Ok(())
    })?;
    let is_known = is_readable
        && has_fixed_versions
        && found.iter().all(|&found| found)
        && giving.len() <= MOST_ORIGINS;
    Ok(is_known.then_some(giving))
}

fn works_out_its_version(script: &Blob) -> bool {
    match script {
        Blob::Content(script) => build_script::works_out_its_version(script),
        Blob::Missing | Blob::TooLarge(_) => false,
    }
}

fn source_info_version(source_info: &Blob) -> Option<String> {
    match source_info {
        Blob::Content(text) => Some(srcinfo::version_of(&String::from_utf8_lossy(text))),
        Blob::Missing | Blob::TooLarge(_) => None,
    }
}

fn build_script_version(script: &Blob) -> Option<String> {
    match script {
        Blob::Content(script) => build_script::literal_version(script),
        Blob::Missing | Blob::TooLarge(_) => None,
    }
}

fn is_what_it_says(
    repository: &Repository,
    commit: &str,
    new: &Snapshot,
) -> Result<bool, RepositoryError> {
    let said = srcinfo::version_of(&repository.source_info(commit)?);
    let built = build_script::literal_version(&new.build_script);
    Ok(built.is_some_and(|built| built == said) && !new.changes_files_on_checkout())
}

fn change_between(old: &Snapshot, new: &Snapshot) -> ScriptChange {
    let differing = differing_paths(&old.tree, &new.tree);
    let (old_installs, new_installs) = (old.install_scripts(), new.install_scripts());
    let is_first =
        old.named_install_scripts().is_empty() && !new.named_install_scripts().is_empty();
    if is_first || !new_installs.is_subset(&old_installs) {
        return ScriptChange::NewInstallScript;
    }
    if !differing.is_disjoint(&old_installs) {
        return ScriptChange::InstallScriptChanged;
    }
    let has_other_changes = differing
        .iter()
        .any(|path| *path != BUILD_SCRIPT.as_bytes());
    if has_other_changes
        && (old.may_have_an_unknown_install_script() || new.may_have_an_unknown_install_script())
    {
        return ScriptChange::InstallScriptChanged;
    }
    if !builds_the_same_way(old, new) {
        return ScriptChange::BuildScriptChanged;
    }
    if has_other_changes {
        return ScriptChange::FilesChanged;
    }
    ScriptChange::Routine
}

fn builds_the_same_way(old: &Snapshot, new: &Snapshot) -> bool {
    let has_same_mode = old
        .build_script_entry()
        .zip(new.build_script_entry())
        .is_some_and(|(old, new)| old.mode == new.mode);
    has_same_mode
        && build_script::differ_only_in_version_and_checksums(&old.build_script, &new.build_script)
}

#[cfg(test)]
mod tests;
