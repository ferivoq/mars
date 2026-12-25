use serde::Deserialize;
use serde_json::Value;

use crate::text::clipped;

const LONGEST_SIM_ID: usize = 128;
const LONGEST_SIM_LABEL: usize = 80;
pub(super) const PHONE_CALLS: &str = "phone_calls";
pub(super) const CALLS_OFF: &str = "calls_off";
const KNOWN_NEEDS: [&str; 2] = [PHONE_CALLS, CALLS_OFF];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sim {
    pub(super) id: String,
    pub(super) label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Sims {
    pub(super) listed: Vec<Sim>,
    pub(super) default: Option<String>,
    needs: Option<String>,
    pub(super) order: u64,
}

#[derive(Deserialize)]
struct ToldSims {
    #[serde(default)]
    sims: Vec<ToldSim>,
    #[serde(default)]
    default: Option<String>,
    #[serde(default)]
    needs: Option<String>,
}

#[derive(Deserialize)]
struct ToldSim {
    id: String,
    #[serde(default)]
    label: String,
}

impl Sims {
    pub(super) fn read(body: &Value, order: u64) -> Option<Self> {
        let told = ToldSims::deserialize(body).ok()?;
        let listed: Vec<Sim> = told
            .sims
            .into_iter()
            .filter(|sim| !sim.id.is_empty() && sim.id.len() <= LONGEST_SIM_ID)
            .map(|sim| Sim {
                id: sim.id,
                label: clipped(&sim.label, LONGEST_SIM_LABEL),
            })
            .collect();
        let default = told
            .default
            .filter(|id| listed.iter().any(|sim| &sim.id == id));
        let needs = told
            .needs
            .filter(|needs| KNOWN_NEEDS.contains(&needs.as_str()));
        Some(Self {
            listed,
            default,
            needs,
            order,
        })
    }

    pub(super) fn can_place(&self) -> bool {
        !self.listed.is_empty()
    }

    pub(super) fn needs(&self) -> Option<&str> {
        self.needs.as_deref()
    }

    fn find(&self, id: &str) -> Option<&Sim> {
        self.listed.iter().find(|sim| sim.id == id)
    }

    pub(super) fn chosen(&self, wanted: &str) -> Option<&Sim> {
        if !wanted.is_empty() {
            return self.find(wanted);
        }
        self.default
            .as_deref()
            .and_then(|id| self.find(id))
            .or_else(|| self.listed.first())
    }
}
