use super::AurUpdate;
use crate::aur::builds::AurPlan;
use crate::aur::builds::PlannedBuild;

const VERB: &str = "update-built";
const REPO_FLAG: &str = "--repo";
const SYSTEM_FIRST_FLAG: &str = "--system-first";

#[derive(Clone, Copy, Debug)]
pub(crate) struct AskedBuild<'a> {
    pub(crate) base: &'a str,
    pub(crate) commit: &'a str,
    pub(crate) package: &'a str,
}

#[must_use]
pub(crate) fn helper_arguments(chosen: &[&AurUpdate], system_first: bool) -> Vec<String> {
    let plan = merged(chosen);
    let builds: Vec<AskedBuild<'_>> = plan
        .builds
        .iter()
        .map(|build| AskedBuild {
            base: &build.base,
            commit: &build.commit,
            package: &build.package,
        })
        .collect();
    let repo = without_repeats(plan.repo_depends.iter().chain(&plan.repo_build_tools));
    let mut arguments = vec![VERB.to_string()];
    arguments.extend(update_built_arguments(&builds, repo, system_first));
    arguments
}

#[must_use]
pub(crate) fn update_built_arguments(
    builds: &[AskedBuild<'_>],
    repo: Vec<String>,
    system_first: bool,
) -> Vec<String> {
    let mut arguments = build_arguments(builds);
    if !repo.is_empty() {
        arguments.push(REPO_FLAG.to_string());
        arguments.extend(repo);
    }
    if system_first {
        arguments.push(SYSTEM_FIRST_FLAG.to_string());
    }
    arguments
}

#[must_use]
pub(crate) fn build_arguments(builds: &[AskedBuild<'_>]) -> Vec<String> {
    builds
        .chunk_by(|build, next| build.base == next.base && build.commit == next.commit)
        .map(|same_base| {
            let packages: Vec<&str> = same_base.iter().map(|build| build.package).collect();
            let AskedBuild { base, commit, .. } = same_base[0];
            format!("{base}@{commit}/{}", packages.join(","))
        })
        .collect()
}

#[must_use]
pub(crate) fn merged(chosen: &[&AurUpdate]) -> AurPlan {
    let plans: Vec<&AurPlan> = chosen.iter().map(|update| &update.plan).collect();
    let mut builds: Vec<PlannedBuild> = Vec::new();
    for base in bases_in_build_order(&plans) {
        let of_base = plans
            .iter()
            .flat_map(|plan| &plan.builds)
            .filter(|build| build.base == base);
        for build in of_base {
            if !builds.iter().any(|known| known.package == build.package) {
                builds.push(build.clone());
            }
        }
    }
    AurPlan {
        builds,
        repo_depends: without_repeats(plans.iter().flat_map(|plan| &plan.repo_depends)),
        repo_build_tools: without_repeats(plans.iter().flat_map(|plan| &plan.repo_build_tools)),
    }
}

fn bases_in_build_order<'a>(plans: &[&'a AurPlan]) -> Vec<&'a str> {
    let orders: Vec<Vec<&str>> = plans.iter().map(|plan| bases_of(plan)).collect();
    let mut left: Vec<&str> = Vec::new();
    for &base in orders.iter().flatten() {
        if !left.contains(&base) {
            left.push(base);
        }
    }
    let mut ordered = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let waits = |base: &str| orders.iter().any(|order| waits_in(order, base, &left));
        let next = left.iter().position(|base| !waits(base)).unwrap_or(0);
        ordered.push(left.remove(next));
    }
    ordered
}

fn bases_of(plan: &AurPlan) -> Vec<&str> {
    let mut bases: Vec<&str> = Vec::new();
    for build in &plan.builds {
        bases.retain(|base| *base != build.base);
        bases.push(&build.base);
    }
    bases
}

fn waits_in(order: &[&str], base: &str, left: &[&str]) -> bool {
    order
        .iter()
        .position(|listed| *listed == base)
        .is_some_and(|position| order[..position].iter().any(|before| left.contains(before)))
}

fn without_repeats<'a>(names: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for name in names {
        if !kept.contains(name) {
            kept.push(name.clone());
        }
    }
    kept
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::aur::builds::BuildTime;
    use crate::aur::updates::ScriptChange;

    pub(in crate::aur::updates) fn update(
        builds: &[(&str, &str)],
        depends: &[&str],
        tools: &[&str],
    ) -> AurUpdate {
        let owned = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
        let builds: Vec<PlannedBuild> = builds
            .iter()
            .map(|&(base, package)| PlannedBuild {
                package: package.to_string(),
                base: base.to_string(),
                version: "2.0-1".to_string(),
                maintainer: None,
                commit: format!("{base}-commit"),
                time: BuildTime::ReadyMade,
                first_time: false,
            })
            .collect();
        let last = builds.last().unwrap().clone();
        AurUpdate {
            base: last.base,
            packages: vec![last.package],
            from: "1.0-1".to_string(),
            to: last.version,
            maintainer: None,
            commit: last.commit,
            change: ScriptChange::Routine,
            files: Vec::new(),
            plan: AurPlan {
                builds,
                repo_depends: owned(depends),
                repo_build_tools: owned(tools),
            },
            also_builds: Vec::new(),
        }
    }

    #[test]
    fn each_base_is_built_once_with_what_it_needs_before_it() {
        let app = update(&[("lib", "lib"), ("app", "app")], &["gtk4"], &["cmake"]);
        let tool = update(
            &[("lib", "lib-extra"), ("tool", "tool"), ("tool", "tool-cli")],
            &["gtk4"],
            &["cmake", "gtk4", "go"],
        );
        assert_eq!(
            helper_arguments(&[&app, &tool], true),
            [
                "update-built",
                "lib@lib-commit/lib,lib-extra",
                "app@app-commit/app",
                "tool@tool-commit/tool,tool-cli",
                "--repo",
                "gtk4",
                "cmake",
                "go",
                "--system-first",
            ]
        );
    }

    #[test]
    fn a_base_chosen_before_the_update_that_needs_it_changed_still_waits_its_turn() {
        let split = update(&[("app", "app")], &[], &[]);
        let lib = update(&[("lib", "lib")], &[], &[]);
        let extra = update(&[("lib", "lib"), ("app", "app-extra")], &[], &[]);
        assert_eq!(
            helper_arguments(&[&split, &lib, &extra], false),
            [
                "update-built",
                "lib@lib-commit/lib",
                "app@app-commit/app,app-extra",
            ]
        );
    }
}
