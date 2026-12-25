use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;

use super::pacman_print::PACMAN_NOTICE;

const BREAKS: &str = " breaks dependency '";
const REQUIRED_BY: &str = "' required by ";
const INSTALLING: &str = "installing ";
const REMOVING: &str = "removing ";
const UNSATISFIED: &str = "unable to satisfy dependency '";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BrokenNeeds {
    first: BrokenNeed,
    others: Vec<BrokenNeed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BrokenNeed {
    pub(super) package: String,
    pub(super) cause: Cause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    Updating(String),
    Removing(String),
    Missing(String),
}

impl BrokenNeeds {
    pub(super) fn told_in(stdout: &str) -> Option<BrokenNeeds> {
        let mut needs: Vec<BrokenNeed> = Vec::new();
        for need in stdout.lines().filter_map(BrokenNeed::told_by) {
            if !needs.iter().any(|known| known.tells_as_much_as(&need)) {
                needs.push(need);
            }
        }
        let mut needs = needs.into_iter();
        Some(BrokenNeeds {
            first: needs.next()?,
            others: needs.collect(),
        })
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &BrokenNeed> {
        std::iter::once(&self.first).chain(&self.others)
    }
}

impl BrokenNeed {
    fn told_by(line: &str) -> Option<BrokenNeed> {
        let notice = line.trim().strip_prefix(PACMAN_NOTICE)?.trim_start();
        let (told, package) = notice.rsplit_once(REQUIRED_BY)?;
        let cause = if let Some(dependency) = told.strip_prefix(UNSATISFIED) {
            Cause::Missing(dependency.to_string())
        } else {
            let (change, _) = told.split_once(BREAKS)?;
            if let Some(removed) = change.strip_prefix(REMOVING) {
                Cause::Removing(removed.to_string())
            } else {
                let updated = change.strip_prefix(INSTALLING)?.split_whitespace().next()?;
                Cause::Updating(updated.to_string())
            }
        };
        Some(BrokenNeed {
            package: package.to_string(),
            cause,
        })
    }

    fn tells_as_much_as(&self, other: &BrokenNeed) -> bool {
        self.package == other.package
            && matches!(self.cause, Cause::Missing(_)) == matches!(other.cause, Cause::Missing(_))
    }
}

impl Display for BrokenNeeds {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let package = &self.first.package;
        match &self.first.cause {
            Cause::Updating(updated) => write!(
                f,
                "Can't update {updated}: {package} needs the version you have now."
            ),
            Cause::Removing(removed) => write!(f, "Can't remove {removed}: {package} needs it."),
            Cause::Missing(dependency) => write!(
                f,
                "{package} needs {dependency}, which none of your package sources has."
            ),
        }?;
        match self.others.len() {
            0 => Ok(()),
            1 => write!(f, " 1 more package has a problem like this."),
            others => write!(f, " {others} more packages have a problem like this."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(stdout: &str) -> String {
        BrokenNeeds::told_in(stdout).unwrap().to_string()
    }

    #[test]
    fn an_update_that_breaks_an_installed_package_names_both() {
        assert_eq!(
            told(
                ":: installing libdisplay-info (0.4.0-1) breaks dependency \
                 'libdisplay-info.so=3-64' required by wlroots0.17\n"
            ),
            "Can't update libdisplay-info: wlroots0.17 needs the version you have now."
        );
    }

    #[test]
    fn removals_and_missing_dependencies_are_told_apart() {
        assert_eq!(
            told(":: removing glib2 breaks dependency 'glib2>=2.80' required by gtk4\n"),
            "Can't remove glib2: gtk4 needs it."
        );
        assert_eq!(
            told(":: unable to satisfy dependency 'libold=1' required by relic\n"),
            "relic needs libold=1, which none of your package sources has."
        );
    }

    #[test]
    fn other_broken_packages_are_counted_once_each() {
        let stdout = ":: installing a (2-1) breaks dependency 'a=1' required by one\n\
            :: installing b (2-1) breaks dependency 'b=1' required by one\n\
            :: installing a (2-1) breaks dependency 'a=1' required by two\n";
        assert!(told(stdout).ends_with(" 1 more package has a problem like this."));
    }

    #[test]
    fn a_missing_dependency_is_kept_beside_the_same_packages_broken_one() {
        let stdout = ":: installing a (2-1) breaks dependency 'a=1' required by one\n\
            :: unable to satisfy dependency 'b=1' required by one\n";
        assert_eq!(BrokenNeeds::told_in(stdout).unwrap().all().count(), 2);
    }

    #[test]
    fn output_without_a_broken_need_tells_nothing() {
        assert_eq!(
            BrokenNeeds::told_in(":: Replace foo with extra/bar? [Y/n]\nzip 3.0-1 extra 9\n"),
            None
        );
    }
}
