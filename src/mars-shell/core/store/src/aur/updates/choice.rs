use super::AurUpdate;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Choice<'update> {
    pub(crate) chosen: Vec<&'update AurUpdate>,
    pub(crate) left_out_too: Vec<LeftOutToo<'update>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LeftOutToo<'update> {
    pub(crate) update: &'update AurUpdate,
    pub(crate) needs: Vec<&'update str>,
}

#[must_use]
pub(crate) fn choice<'update>(
    offered: &[&'update AurUpdate],
    is_wanted: impl Fn(&AurUpdate) -> bool,
) -> Choice<'update> {
    let left_out: Vec<&str> = offered
        .iter()
        .filter(|update| !is_wanted(update))
        .map(|update| update.base.as_str())
        .collect();
    let mut choice = Choice::default();
    for &update in offered {
        if left_out.contains(&update.base.as_str()) {
            continue;
        }
        let mut needs = update.needed_updates();
        needs.retain(|base| left_out.contains(base));
        if needs.is_empty() {
            choice.chosen.push(update);
        } else {
            choice.left_out_too.push(LeftOutToo { update, needs });
        }
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::super::ScriptChange;
    use super::super::also_built::tests::app_building_lib;
    use super::*;

    #[test]
    fn leaving_an_update_out_leaves_out_every_one_that_builds_it() {
        let [app, lib] = app_building_lib(ScriptChange::NewInstallScript);
        let without_lib = choice(&[&app, &lib], |update| update.base != "lib");
        assert_eq!(
            without_lib,
            Choice {
                chosen: Vec::new(),
                left_out_too: vec![LeftOutToo {
                    update: &app,
                    needs: vec!["lib"],
                }],
            }
        );
    }

    #[test]
    fn an_update_can_go_without_the_ones_that_build_it() {
        let [app, lib] = app_building_lib(ScriptChange::Routine);
        let only_lib = choice(&[&app, &lib], |update| update.base == "lib");
        assert_eq!(only_lib.chosen, [&lib]);
        assert!(only_lib.left_out_too.is_empty());
        assert_eq!(choice(&[&app, &lib], |_| true).chosen, [&app, &lib]);
        assert_eq!(choice(&[&app, &lib], |_| false), Choice::default());
    }
}
