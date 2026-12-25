use jiff::tz::TimeZone;
use serde_json::{Map, Value, json};

use super::super::look;
use super::state::PhoneState;
use crate::util::phone_number;

const MS_PER_SECOND: i64 = 1000;
const NO_NUMBER: &str = "Unknown number";

pub(in super::super) struct Around<'a> {
    pub phone: &'a PhoneState,
    pub now: i64,
    pub tz: &'a TimeZone,
}

fn same_caller(head: &Map<String, Value>, next: &Map<String, Value>) -> bool {
    match (look::text(head, "person"), look::text(next, "person")) {
        ("", "") => {
            let digits =
                |call: &Map<String, Value>| phone_number::digits(look::text(call, "number"));
            digits(head) == digits(next)
        }
        (head, next) => head == next,
    }
}

fn same_run(head: &Map<String, Value>, next: &Map<String, Value>) -> bool {
    look::text(head, "kind") == look::text(next, "kind") && same_caller(head, next)
}

struct Run<'a> {
    head: &'a Map<String, Value>,
    oldest: &'a Map<String, Value>,
    count: usize,
}

impl<'a> Run<'a> {
    fn id(&self) -> &'a str {
        look::text(self.oldest, "id")
    }
}

fn runs(calls: &[Map<String, Value>]) -> Vec<Run<'_>> {
    let mut out: Vec<Run<'_>> = Vec::new();
    for call in calls {
        match out.last_mut() {
            Some(run) if same_run(run.head, call) => {
                run.oldest = call;
                run.count += 1;
            }
            _ => out.push(Run {
                head: call,
                oldest: call,
                count: 1,
            }),
        }
    }
    out
}

fn name_of(call: &Map<String, Value>) -> String {
    let number = look::text(call, "number");
    match look::text(call, "name") {
        "" => phone_number::parse(number).map_or_else(
            || match number {
                "" => NO_NUMBER.to_string(),
                other => other.to_string(),
            },
            |parsed| parsed.shown,
        ),
        name => name.to_string(),
    }
}

fn row(run: &Run<'_>, around: &Around<'_>) -> Value {
    let call = run.head;
    let when = look::int(call.get("when")) / MS_PER_SECOND;
    let mut row = json!({"type": "call", "id": run.id(),
                         "number": look::text(call, "number"), "name": name_of(call),
                         "kind": look::text(call, "kind"),
                         "when": look::when(when, around.now, around.tz), "count": run.count});
    let person = look::text(call, "person");
    if !person.is_empty() {
        row["person"] = person.into();
    }
    let picture = look::text(call, "picture_path");
    if !picture.is_empty() {
        row["picture"] = picture.into();
    }
    let sim_id = look::text(call, "sim_id");
    if let Some(sim) = around.phone.sim_label(sim_id) {
        row["sim"] = sim.into();
    }
    if !sim_id.is_empty() {
        row["sim_id"] = sim_id.into();
    }
    row
}

pub(in super::super) fn rows(calls: &[Map<String, Value>], around: &Around<'_>) -> Vec<Value> {
    runs(calls).iter().map(|run| row(run, around)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(id: &str, number: &str, kind: &str) -> Map<String, Value> {
        json!({"id": id, "number": number, "kind": kind, "when": 1_700_000_000_000_i64})
            .as_object()
            .unwrap()
            .clone()
    }

    fn of(mut call: Map<String, Value>, person: &str) -> Map<String, Value> {
        call.insert("person".into(), person.into());
        call
    }

    fn phone() -> PhoneState {
        PhoneState::of(
            "Phone",
            &json!({"linked": true, "sims": [{"id": "s1", "label": "Carrier A"},
                                              {"id": "s2", "label": "Carrier B"}]}),
        )
        .unwrap()
    }

    fn counted(calls: &[Map<String, Value>]) -> Vec<(&str, usize)> {
        runs(calls)
            .iter()
            .map(|run| (run.id(), run.count))
            .collect()
    }

    #[test]
    fn runs_of_one_caller_and_kind_fold_into_one_row() {
        let calls = [
            call("1", "+1 555 0100", "missed"),
            call("2", "+15550100", "missed"),
            call("3", "+15550100", "in"),
            call("4", "+15550100", "missed"),
        ];
        assert_eq!(counted(&calls), [("2", 2), ("3", 1), ("4", 1)]);
    }

    #[test]
    fn a_call_that_joins_a_run_leaves_its_row_the_same_id() {
        let before = [
            call("2", "+15550100", "missed"),
            call("1", "+15550100", "missed"),
        ];
        let after = [
            call("3", "+15550100", "missed"),
            before[0].clone(),
            before[1].clone(),
        ];
        assert_eq!(counted(&before), [("1", 2)]);
        assert_eq!(counted(&after), [("1", 3)]);
    }

    #[test]
    fn a_person_folds_by_who_it_is_not_by_the_number_written() {
        let calls = [
            of(call("1", "+1 555 0100", "missed"), "p1"),
            of(call("2", "555 0100", "missed"), "p1"),
            call("3", "555 0100", "missed"),
            of(call("4", "555 0101", "missed"), "p2"),
            of(call("5", "555 0101", "missed"), "p3"),
        ];
        assert_eq!(counted(&calls), [("2", 2), ("3", 1), ("4", 1), ("5", 1)]);
    }

    #[test]
    fn a_row_carries_the_daemons_person_picture_and_name_and_its_sim() {
        let phone = phone();
        let tz = TimeZone::UTC;
        let around = Around {
            phone: &phone,
            now: 1_700_000_100,
            tz: &tz,
        };
        let mut known = of(call("1", "+15550142", "out"), "p1");
        known.insert("name".into(), "Alice Martin".into());
        known.insert("picture".into(), "aa".into());
        known.insert("picture_path".into(), "/p/p1.jpg".into());
        known.insert("sim_id".into(), "s2".into());
        let got = rows(
            &[
                known,
                call("2", "+1-555-0199", "in"),
                call("3", "", "missed"),
            ],
            &around,
        );
        assert_eq!(
            (
                &got[0]["name"],
                &got[0]["person"],
                &got[0]["picture"],
                &got[0]["sim"],
                &got[0]["count"]
            ),
            (
                &json!("Alice Martin"),
                &json!("p1"),
                &json!("/p/p1.jpg"),
                &json!("Carrier B"),
                &json!(1)
            )
        );
        assert_eq!(got[0]["sim_id"], "s2");
        assert!(got[1].get("sim_id").is_none());
        assert_eq!(got[0]["type"], "call");
        assert_eq!(got[0]["when"], "22:13");
        assert_eq!(got[1]["name"], "+1-555-0199");
        assert!(got[1].get("person").is_none());
        assert!(got[1].get("picture").is_none());
        assert_eq!(got[2]["name"], NO_NUMBER);
    }
}
