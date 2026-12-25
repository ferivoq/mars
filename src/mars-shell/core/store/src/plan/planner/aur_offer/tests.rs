use std::time::Duration;

use super::super::rows::Reason;
use super::super::rows::aur_rows;
use super::*;
use crate::aur::AurWaiting;
use crate::aur::BuildTime;
use crate::aur::FileChange;
use crate::aur::FileState;
use crate::aur::PlannedBuild;
use crate::aur::ScriptChange;

const COMMIT: &str = "1111111111111111111111111111111111111111";
const INSTALLED: [&str; 4] = ["libtide", "notekeep-bin", "skylark", "tidechart"];

fn build(package: &str, base: &str, time: BuildTime) -> PlannedBuild {
    PlannedBuild {
        package: package.to_string(),
        base: base.to_string(),
        version: "2.0-1".to_string(),
        maintainer: Some("alice".to_string()),
        commit: COMMIT.to_string(),
        time,
        first_time: false,
    }
}

fn script(line: &str) -> FileChange {
    FileChange {
        name: "PKGBUILD".to_string(),
        lines: vec![line.to_string()],
        cut: 3,
        state: FileState::Changed,
    }
}

fn update(base: &str, change: ScriptChange, builds: Vec<PlannedBuild>) -> AurUpdate {
    AurUpdate {
        base: base.to_string(),
        packages: vec![base.to_string()],
        from: "1.0-1".to_string(),
        to: "2.0-1".to_string(),
        maintainer: Some("alice".to_string()),
        commit: COMMIT.to_string(),
        change,
        files: vec![script("+pkgver=2.0")],
        plan: AurPlan {
            builds,
            repo_depends: vec!["gtk4".to_string()],
            repo_build_tools: vec![format!("{base}-tool")],
        },
        also_builds: Vec::new(),
    }
}

fn also(base: &str, change: ScriptChange, is_update: bool) -> AlsoBuilt {
    AlsoBuilt {
        base: base.to_string(),
        packages: vec![base.to_string()],
        maintainer: Some("bob".to_string()),
        commit: COMMIT.to_string(),
        to: "2.0-1".to_string(),
        change,
        files: vec![script(&format!("+pkgname={base}"))],
        is_update,
    }
}

fn about(minutes: u64) -> BuildTime {
    BuildTime::About(Duration::from_mins(minutes))
}

fn waiting() -> AurWaiting {
    let mut tidechart = update(
        "tidechart",
        ScriptChange::Routine,
        vec![
            build("libtide", "libtide", about(2)),
            build("libmoon", "libmoon", about(1)),
            build("tidechart", "tidechart", about(8)),
        ],
    );
    tidechart.also_builds = vec![
        also("libtide", ScriptChange::Routine, true),
        also("libmoon", ScriptChange::NewInstallScript, false),
    ];
    AurWaiting {
        updates: vec![
            tidechart,
            update(
                "notekeep-bin",
                ScriptChange::Routine,
                vec![build("notekeep-bin", "notekeep-bin", BuildTime::ReadyMade)],
            ),
            update(
                "libtide",
                ScriptChange::Routine,
                vec![
                    build("libtide", "libtide", about(2)),
                    build("libtide-docs", "libtide", about(2)),
                ],
            ),
        ],
        unread: vec!["skylark".to_string()],
    }
}

fn installed(names: &[&str], version: &str) -> PackageDbs {
    let descs: Vec<(&str, String)> = names
        .iter()
        .map(|name| (*name, format!("%NAME%\n{name}\n\n%VERSION%\n{version}\n\n")))
        .collect();
    let descs: Vec<(&str, &str)> = descs
        .iter()
        .map(|(name, desc)| (*name, desc.as_str()))
        .collect();
    PackageDbs::of_descs(&descs, &[])
}

fn offer_with(packages: &PackageDbs) -> AurOffer {
    let answer = AurAnswer {
        waiting: &waiting(),
        reached: true,
    };
    AurOffer::made(&answer, packages, None)
}

fn offer() -> AurOffer {
    offer_with(&installed(&INSTALLED, "1.0-1"))
}

fn names(bases: &[&str]) -> Vec<String> {
    bases.iter().map(|base| (*base).to_string()).collect()
}

fn listed(plan: &Value) -> Vec<&str> {
    let updates = plan["aur_updates"].as_array().unwrap();
    updates
        .iter()
        .map(|update| update["name"].as_str().unwrap())
        .collect()
}

#[test]
fn an_offer_lists_each_update_by_name_and_selects_only_routine_ones() {
    let mut plan = json!({"aur": []});
    offer().put_into(&mut plan);
    assert_eq!(listed(&plan), ["libtide", "notekeep-bin", "tidechart"]);
    let updates = &plan["aur_updates"];
    assert_eq!(updates[0]["selected"], true);
    assert_eq!(updates[1]["selected"], true);
    assert_eq!(updates[1]["builds"], false);
    assert!(updates[1]["minutes"].is_null());
    let tidechart = &updates[2];
    assert_eq!(tidechart["selected"], false);
    assert_eq!(tidechart["id"], "pkg:tidechart");
    assert_eq!(tidechart["builds"], true);
    assert_eq!(tidechart["minutes"], 11);
    assert_eq!(tidechart["maintainer"], "alice");
    assert_eq!(
        tidechart["files"],
        json!([{
            "name": "PKGBUILD",
            "state": "changed",
            "lines": ["+pkgver=2.0"],
            "cut": 3,
        }])
    );
    assert_eq!(plan["aur_unread"], json!(["skylark"]));
    assert_eq!(plan["aur_checked"], true);
    assert_eq!(plan["aur_checking"], false);
    assert_eq!(plan["aur"], json!([]));
}

#[test]
fn an_update_says_what_else_it_builds_with_its_scripts_and_worst_mark() {
    let mut plan = json!({});
    offer().put_into(&mut plan);
    let tidechart = &plan["aur_updates"][2];
    assert_eq!(tidechart["mark"], "New install script");
    assert_eq!(tidechart["needs"], json!(["libtide"]));
    let also = &tidechart["also_builds"];
    assert_eq!(also[0]["base"], "libtide");
    assert_eq!(also[0]["update"], true);
    assert_eq!(also[1]["base"], "libmoon");
    assert_eq!(also[1]["update"], false);
    assert_eq!(also[1]["maintainer"], "bob");
    assert_eq!(also[1]["commit"], COMMIT);
    assert_eq!(also[1]["files"][0]["lines"], json!(["+pkgname=libmoon"]));
}

#[test]
fn an_update_installed_since_the_look_is_no_longer_offered() {
    let mut plan = json!({});
    offer_with(&installed(&["notekeep-bin", "tidechart"], "1.0-1")).put_into(&mut plan);
    assert_eq!(listed(&plan), ["notekeep-bin", "tidechart"]);
    assert_eq!(plan["aur_unread"], json!([]));
    offer_with(&installed(&INSTALLED, "2.0-1")).put_into(&mut plan);
    assert!(listed(&plan).is_empty());
}

#[test]
fn an_unreached_aur_still_offers_what_was_found_before_and_says_so() {
    let mut plan = json!({});
    let answer = AurAnswer {
        waiting: &waiting(),
        reached: false,
    };
    AurOffer::made(&answer, &installed(&INSTALLED, "1.0-1"), None).put_into(&mut plan);
    assert_eq!(plan["aur_checked"], false);
    assert_eq!(listed(&plan).len(), 3);
}

#[test]
fn only_chosen_updates_and_what_they_need_are_built() {
    let offer = offer();
    let built = |bases: &[&str]| -> Vec<String> {
        let plan = offer.builds_of(&names(bases)).unwrap();
        plan.builds.into_iter().map(|build| build.package).collect()
    };
    assert_eq!(offer.builds_of(&[]).unwrap(), AurPlan::default());
    assert_eq!(built(&["notekeep-bin"]), ["notekeep-bin"]);
    assert_eq!(
        built(&["tidechart", "libtide", "tidechart"]),
        ["libtide", "libtide-docs", "libmoon", "tidechart"]
    );
}

#[test]
fn an_update_chosen_without_one_it_needs_is_refused_by_name() {
    let refused = offer().builds_of(&names(&["tidechart"])).unwrap_err();
    assert_eq!(
        refused,
        ChoiceError::NeedsAnother {
            update: "tidechart".to_string(),
            needs: "libtide".to_string(),
        }
    );
    assert_eq!(refused.code(), "bad_request");
}

#[test]
fn choosing_an_update_the_plan_does_not_offer_is_refused() {
    let refused = offer()
        .builds_of(&names(&["notekeep-bin", "skylark"]))
        .unwrap_err();
    assert_eq!(refused, ChoiceError::UnknownUpdate("skylark".to_string()));
    assert_eq!(refused.code(), "bad_request");
}

#[test]
fn a_choice_needs_a_kept_update_all_plan_and_a_list_of_bases() {
    let mut plans = KeptPlans::default();
    let mut keep = |id: &str, kind: &str, offer: Option<AurOffer>| {
        plans.keep(KeptPlan {
            plan: json!({"id": id, "kind": kind}),
            offer: offer.map(Arc::new),
        });
    };
    keep("plan-1", "update_all", Some(offer()));
    keep("plan-2", "install", None);
    keep("plan-3", "update_all", None);
    let asked =
        |plan: &str, bases: Value| AurChoice::asked(&json!({"plan": plan, "bases": bases}), &plans);
    let refused = |plan: &str, bases: Value| asked(plan, bases).err().unwrap();
    let choice = asked("plan-1", json!(["libtide"])).unwrap();
    let mut plan = json!({});
    choice.put_into(&mut plan);
    assert_eq!(plan["aur_chosen"], json!(["libtide"]));
    assert_eq!(listed(&plan).len(), 3);
    assert_eq!(
        refused("plan-2", json!(["libtide"])),
        ChoiceError::NotUpdateAll
    );
    assert_eq!(refused("plan-3", json!([])), ChoiceError::StillChecking);
    assert_eq!(refused("plan-4", json!([])), ChoiceError::PlanGone);
    assert_eq!(refused("plan-1", Value::Null), ChoiceError::Unreadable);
    assert_eq!(refused("plan-1", json!([1])), ChoiceError::Unreadable);
}

#[test]
fn a_chosen_update_is_an_update_and_a_new_aur_package_a_dependency() {
    let dbs = installed(&["libtide", "tidechart"], "1.0-1");
    let builds = offer()
        .builds_of(&names(&["libtide", "tidechart"]))
        .unwrap();
    let rows: Vec<(String, Reason)> = aur_rows(&builds, &Change::UpdateAll, &dbs)
        .map(|row| (row.name, row.reason))
        .collect();
    assert_eq!(
        rows,
        [
            ("libtide".to_string(), Reason::Update),
            ("libtide-docs".to_string(), Reason::Dependency),
            ("libmoon".to_string(), Reason::Dependency),
            ("tidechart".to_string(), Reason::Update),
        ]
    );
}
