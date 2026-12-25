use super::AurUpdate;
use super::FileChange;
use super::ScriptChange;
use super::UnreadError;
use super::comparison;
use super::shown_text::shown;
use crate::aur::builds::PlannedBuild;
use crate::aur::pinned::Pinned;
use crate::pacman::PackageDbs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AlsoBuilt {
    pub(crate) base: String,
    pub(crate) packages: Vec<String>,
    pub(crate) maintainer: Option<String>,
    pub(crate) commit: String,
    pub(crate) to: String,
    pub(crate) change: ScriptChange,
    pub(crate) files: Vec<FileChange>,
    pub(crate) is_update: bool,
}

pub(super) fn read_beside(
    update: &AurUpdate,
    offered: &[AurUpdate],
    dbs: &PackageDbs,
) -> Result<Vec<AlsoBuilt>, UnreadError> {
    let mut others: Vec<Vec<&PlannedBuild>> = Vec::new();
    for build in &update.plan.builds {
        if build.base == update.base {
            continue;
        }
        match others.iter_mut().find(|same| same[0].base == build.base) {
            Some(same) => same.push(build),
            None => others.push(vec![build]),
        }
    }
    others
        .iter()
        .map(|builds| {
            let offered = offered.iter().find(|other| other.base == builds[0].base);
            offered.map_or_else(
                || not_offered(builds, dbs),
                |other| Ok(AlsoBuilt::of_update(other, builds)),
            )
        })
        .collect()
}

fn not_offered(builds: &[&PlannedBuild], dbs: &PackageDbs) -> Result<AlsoBuilt, UnreadError> {
    let first = builds[0];
    let pinned = Pinned::fetched(&first.base)?;
    if builds.iter().any(|build| build.commit != pinned.commit) {
        return Err(UnreadError::Moved);
    }
    let is_new = builds
        .iter()
        .all(|build| dbs.installed(&build.package).is_none());
    let comparison = if is_new {
        comparison::of_new_package(pinned.repository(), &pinned.commit)?
    } else {
        comparison::compared(pinned.repository(), &pinned.commit, None)?
    };
    Ok(AlsoBuilt {
        base: first.base.clone(),
        packages: packages_of(builds),
        maintainer: first.maintainer.as_ref().map(|name| shown(name.as_bytes())),
        commit: pinned.commit,
        to: shown(first.version.as_bytes()),
        change: comparison.change,
        files: comparison.files,
        is_update: false,
    })
}

fn packages_of(builds: &[&PlannedBuild]) -> Vec<String> {
    builds.iter().map(|build| build.package.clone()).collect()
}

impl AlsoBuilt {
    fn of_update(update: &AurUpdate, builds: &[&PlannedBuild]) -> AlsoBuilt {
        AlsoBuilt {
            base: update.base.clone(),
            packages: packages_of(builds),
            maintainer: update.maintainer.clone(),
            commit: update.commit.clone(),
            to: update.to.clone(),
            change: update.change,
            files: update.files.clone(),
            is_update: true,
        }
    }
}

impl AurUpdate {
    #[must_use]
    pub(crate) fn is_routine(&self) -> bool {
        self.change.is_routine() && self.also_builds.is_empty()
    }

    #[must_use]
    pub(crate) fn mark(&self) -> Option<String> {
        self.worst_change().mark().or_else(|| {
            let others = self.other_bases()?;
            Some(format!("Also builds {others}"))
        })
    }

    #[must_use]
    pub(crate) fn terminal_words(&self) -> Option<String> {
        let changed = self.worst_change().terminal_words().map(String::from);
        let others = self
            .other_bases()
            .map(|others| format!("also builds {others}"));
        let words: Vec<String> = changed.into_iter().chain(others).collect();
        (!words.is_empty()).then(|| words.join(" · "))
    }

    #[must_use]
    pub(crate) fn needed_updates(&self) -> Vec<&str> {
        self.also_builds
            .iter()
            .filter(|other| other.is_update)
            .map(|other| other.base.as_str())
            .collect()
    }

    fn worst_change(&self) -> ScriptChange {
        self.also_builds
            .iter()
            .map(|other| other.change)
            .fold(self.change, Ord::max)
    }

    fn other_bases(&self) -> Option<String> {
        let bases: Vec<&str> = self
            .also_builds
            .iter()
            .map(|other| other.base.as_str())
            .collect();
        (!bases.is_empty()).then(|| bases.join(", "))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::merged_plan::tests::update;
    use super::*;

    pub(in crate::aur::updates) fn app_building_lib(lib: ScriptChange) -> [AurUpdate; 2] {
        let lib = AurUpdate {
            change: lib,
            files: vec![FileChange {
                name: "lib.install".to_string(),
                lines: vec!["+id".to_string()],
                cut: 0,
                state: super::super::FileState::Added,
            }],
            ..update(&[("lib", "lib"), ("lib", "lib-docs")], &[], &[])
        };
        let mut app = update(&[("lib", "lib"), ("app", "app")], &[], &[]);
        let offered = [app.clone(), lib.clone()];
        app.also_builds = read_beside(&app, &offered, &PackageDbs::default()).unwrap();
        [app, lib]
    }

    #[test]
    fn an_update_is_marked_by_the_worst_of_all_it_builds_and_shows_their_files() {
        let [app, lib] = app_building_lib(ScriptChange::NewInstallScript);
        assert_eq!(app.change, ScriptChange::Routine);
        assert!(!app.is_routine());
        assert_eq!(app.mark().as_deref(), Some("New install script"));
        assert_eq!(
            app.terminal_words().as_deref(),
            Some("new install script, runs as root · also builds lib")
        );
        assert_eq!(app.also_builds.len(), 1);
        assert_eq!(app.also_builds[0].packages, ["lib"]);
        assert_eq!(app.also_builds[0].files, lib.files);
        assert_eq!(app.needed_updates(), ["lib"]);
        assert!(lib.needed_updates().is_empty());
    }

    #[test]
    fn its_own_mark_stays_when_the_other_package_is_routine() {
        let [mut app, lib] = app_building_lib(ScriptChange::Routine);
        assert!(lib.is_routine());
        assert_eq!(lib.mark(), None);
        assert!(!app.is_routine());
        assert_eq!(app.mark().as_deref(), Some("Also builds lib"));
        assert_eq!(app.terminal_words().as_deref(), Some("also builds lib"));
        app.change = ScriptChange::FilesChanged;
        assert_eq!(app.mark().as_deref(), Some("Package files changed"));
        assert_eq!(
            app.terminal_words().as_deref(),
            Some("package files changed · also builds lib")
        );
    }
}
