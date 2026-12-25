use serde_json::{Map, Value, json};

use super::super::look::text;

const FEWEST_SIMS_NAMED: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Sim {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Stamps {
    pub calls: u64,
    pub people: u64,
    pub pictures: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct PhoneState {
    pub service: String,
    pub device: String,
    pub device_name: String,
    pub linked: bool,
    pub sims: Vec<Sim>,
    pub default_sim: String,
    pub missed: u64,
    pub needs: Vec<String>,
    pub stamps: Stamps,
}

fn count(prop: &Map<String, Value>, key: &str) -> u64 {
    prop.get(key).and_then(Value::as_u64).unwrap_or_default()
}

fn sims_of(prop: &Map<String, Value>) -> Vec<Sim> {
    prop.get("sims")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|sim| Sim {
            id: text(sim, "id").to_string(),
            label: text(sim, "label").to_string(),
        })
        .filter(|sim| !sim.id.is_empty())
        .collect()
}

fn needs_of(prop: &Map<String, Value>) -> Vec<String> {
    prop.get("needs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

impl PhoneState {
    pub(in super::super) fn of(service: &str, prop: &Value) -> Option<PhoneState> {
        let prop = prop.as_object().filter(|prop| !prop.is_empty())?;
        Some(PhoneState {
            service: service.to_string(),
            device: text(prop, "device").to_string(),
            device_name: text(prop, "name").to_string(),
            linked: prop.get("linked").and_then(Value::as_bool) == Some(true),
            sims: sims_of(prop),
            default_sim: text(prop, "default_sim").to_string(),
            missed: count(prop, "missed"),
            needs: needs_of(prop),
            stamps: Stamps {
                calls: count(prop, "calls"),
                people: count(prop, "people"),
                pictures: count(prop, "pictures"),
            },
        })
    }

    pub(in super::super) fn on(&self) -> bool {
        self.linked && !self.sims.is_empty()
    }

    pub(in super::super) fn sim_label(&self, id: &str) -> Option<String> {
        if self.sims.len() < FEWEST_SIMS_NAMED || id.is_empty() {
            return None;
        }
        let label = self
            .sims
            .iter()
            .find(|sim| sim.id == id)
            .map_or(id, |sim| sim.label.as_str());
        Some(label.to_string())
    }

    pub(in super::super) fn topic(&self) -> Value {
        let sims: Vec<Value> = self
            .sims
            .iter()
            .map(|sim| json!({"id": sim.id, "label": sim.label}))
            .collect();
        json!({"on": self.on(), "device": self.device, "device_name": self.device_name,
               "linked": self.linked, "sims": sims, "default_sim": self.default_sim,
               "missed": self.missed, "needs": self.needs})
    }
}

pub(in super::super) fn off_topic() -> Value {
    json!({"on": false, "device": "", "device_name": "", "linked": false, "sims": [],
           "default_sim": "", "missed": 0, "needs": []})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop() -> Value {
        json!({"device": "d1", "name": "Pixel", "linked": true,
               "sims": [{"id": "s1", "label": "Carrier A"}, {"id": "s2", "label": "Carrier B"}],
               "default_sim": "s1", "missed": 2, "needs": ["contacts", "phone_calls"],
               "calls": 3, "people": 4,
               "pictures": 5})
    }

    #[test]
    fn the_property_reads_into_the_topic() {
        let phone = PhoneState::of("Phone", &prop()).unwrap();
        assert!(phone.on());
        assert_eq!(
            phone.stamps,
            Stamps {
                calls: 3,
                people: 4,
                pictures: 5
            }
        );
        let topic = phone.topic();
        assert_eq!(topic["device_name"], "Pixel");
        assert_eq!(topic["sims"][1]["label"], "Carrier B");
        assert_eq!(topic["missed"], 2);
        assert_eq!(topic["needs"], json!(["contacts", "phone_calls"]));
        assert_eq!(topic["default_sim"], "s1");
    }

    #[test]
    fn an_empty_property_is_no_phone_and_one_without_sims_is_off() {
        assert_eq!(PhoneState::of("Phone", &json!({})), None);
        assert_eq!(PhoneState::of("Phone", &Value::Null), None);
        let mut no_sims = prop();
        no_sims["sims"] = json!([]);
        assert!(!PhoneState::of("Phone", &no_sims).unwrap().on());
        let mut away = prop();
        away["linked"] = json!(false);
        away["sims"] = json!([]);
        let away = PhoneState::of("Phone", &away).unwrap();
        assert!(!away.on());
        assert_eq!(away.topic()["device_name"], "Pixel");
    }

    #[test]
    fn a_sim_is_named_only_on_a_phone_with_two() {
        let phone = PhoneState::of("Phone", &prop()).unwrap();
        assert_eq!(phone.sim_label("s2").as_deref(), Some("Carrier B"));
        assert_eq!(phone.sim_label(""), None);
        let mut one = prop();
        one["sims"] = json!([{"id": "s1", "label": "Carrier A"}]);
        assert_eq!(PhoneState::of("Phone", &one).unwrap().sim_label("s1"), None);
    }
}
