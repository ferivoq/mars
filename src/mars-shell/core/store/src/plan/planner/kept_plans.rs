use std::collections::VecDeque;
use std::sync::Arc;

use serde_json::Value;

use super::aur_offer::AurOffer;

const KEPT_PLANS: usize = 8;

#[derive(Default)]
pub(crate) struct KeptPlans {
    plans: VecDeque<KeptPlan>,
}

pub(crate) struct KeptPlan {
    pub(crate) plan: Value,
    pub(crate) offer: Option<Arc<AurOffer>>,
}

impl KeptPlans {
    pub(crate) fn keep(&mut self, kept: KeptPlan) {
        if self.plans.len() == KEPT_PLANS {
            self.plans.pop_front();
        }
        self.plans.push_back(kept);
    }

    pub(crate) fn mark_used(&mut self, id: &str) {
        let at = self.plans.iter().position(|kept| kept.plan["id"] == id);
        if let Some(used) = at.and_then(|at| self.plans.remove(at)) {
            self.plans.push_back(used);
        }
    }

    #[must_use]
    pub(crate) fn kept(&self, id: &str) -> Option<&KeptPlan> {
        self.plans.iter().find(|kept| kept.plan["id"] == id)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn kept(id: usize) -> KeptPlan {
        KeptPlan {
            plan: json!({"id": format!("plan-{id}")}),
            offer: None,
        }
    }

    #[test]
    fn the_newest_plans_stay_and_the_oldest_goes_first() {
        let mut plans = KeptPlans::default();
        for id in 0..=KEPT_PLANS {
            plans.keep(kept(id));
        }
        assert!(plans.kept("plan-0").is_none());
        for id in 1..=KEPT_PLANS {
            let id = format!("plan-{id}");
            assert_eq!(plans.kept(&id).unwrap().plan["id"], id);
        }
    }

    #[test]
    fn a_plan_in_use_outlives_the_plans_made_from_it() {
        let mut plans = KeptPlans::default();
        plans.keep(kept(0));
        for id in 1..=2 * KEPT_PLANS {
            plans.mark_used("plan-0");
            plans.keep(kept(id));
        }
        assert!(plans.kept("plan-0").is_some());
        assert!(plans.kept("plan-1").is_none());
    }
}
