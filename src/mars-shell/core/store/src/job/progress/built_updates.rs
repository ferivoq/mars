use std::collections::HashMap;
use std::collections::HashSet;

use serde_json::Value;

use super::Step;

const UPDATE_ALL: &str = "update_all";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct BuiltUpdates {
    names_by_base: HashMap<String, String>,
    builds: u64,
    begun: u64,
    at_work: Option<String>,
    pub(super) not_built: Vec<String>,
}

impl BuiltUpdates {
    #[must_use]
    pub(super) fn planned(plan: &Value) -> Option<BuiltUpdates> {
        let bases: HashSet<&str> = listed(plan, "aur")
            .iter()
            .filter_map(|build| build["base"].as_str())
            .collect();
        if plan["kind"] != UPDATE_ALL || bases.is_empty() {
            return None;
        }
        let names_by_base = listed(plan, "aur_updates")
            .iter()
            .filter_map(|update| {
                let base = update["base"].as_str()?;
                let name = update["name"].as_str()?;
                Some((base.to_string(), name.to_string()))
            })
            .collect();
        Some(BuiltUpdates {
            names_by_base,
            builds: u64::try_from(bases.len()).unwrap_or(u64::MAX),
            begun: 0,
            at_work: None,
            not_built: Vec::new(),
        })
    }

    pub(super) fn began(&mut self, base: &str) {
        self.begun += 1;
        self.at_work = Some(self.name_of(base));
    }

    pub(super) fn ended_without(&mut self, bases: &[String]) {
        self.at_work = None;
        self.not_built = bases.iter().map(|base| self.name_of(base)).collect();
    }

    #[must_use]
    pub(super) fn step(&self) -> Option<Step> {
        Some(Step {
            n: self.begun,
            of: self.builds.max(self.begun),
            package: self.at_work.clone()?,
        })
    }

    fn name_of(&self, base: &str) -> String {
        self.names_by_base
            .get(base)
            .map_or(base, String::as_str)
            .to_string()
    }
}

fn listed<'plan>(plan: &'plan Value, field: &str) -> &'plan [Value] {
    plan[field].as_array().map_or(&[], Vec::as_slice)
}
