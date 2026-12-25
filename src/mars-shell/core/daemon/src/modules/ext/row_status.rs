use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use tokio::sync::watch;

use crate::util::shown_text::one_line;

pub(super) const OWN_TOPIC: &str = "status";
const TEXT_MOST_CHARS: usize = 80;
const LABEL_MOST_CHARS: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    text: String,
    needs_you: bool,
    button: Option<LineButton>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LineButton {
    label: String,
    verb: String,
}

impl Line {
    #[must_use]
    pub(super) fn read(value: &Value, commands: &BTreeSet<String>) -> Option<Line> {
        Some(Line {
            text: one_line(value.get("text")?.as_str()?, TEXT_MOST_CHARS)?,
            needs_you: value.get("needs_you").and_then(Value::as_bool) == Some(true),
            button: value
                .get("button")
                .and_then(|button| LineButton::read(button, commands)),
        })
    }
}

impl LineButton {
    fn read(value: &Value, commands: &BTreeSet<String>) -> Option<LineButton> {
        let verb = value.get("verb")?.as_str()?;
        Some(LineButton {
            label: one_line(value.get("label")?.as_str()?, LABEL_MOST_CHARS)?,
            verb: commands.get(verb)?.clone(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RowStatus {
    stopped: bool,
    line: Option<Line>,
}

#[derive(Debug, Default)]
pub(super) struct RowStatuses {
    rows: BTreeMap<String, RowStatus>,
}

#[derive(Clone)]
pub(super) struct Reporter {
    id: String,
    statuses: watch::Sender<RowStatuses>,
}

impl Reporter {
    #[must_use]
    pub(super) fn of(id: &str, statuses: &watch::Sender<RowStatuses>) -> Reporter {
        Reporter {
            id: id.to_string(),
            statuses: statuses.clone(),
        }
    }

    pub(super) fn stopped(&self, stopped: bool) {
        self.change(|row| row.stopped = stopped);
    }

    pub(super) fn line(&self, line: Option<Line>) {
        self.change(|row| row.line = line);
    }

    pub(super) fn forget(&self) {
        self.change(|row| *row = RowStatus::default());
    }

    fn change(&self, change: impl FnOnce(&mut RowStatus)) {
        self.statuses
            .send_if_modified(|statuses| statuses.change(&self.id, change));
    }
}

impl RowStatuses {
    fn change(&mut self, id: &str, change: impl FnOnce(&mut RowStatus)) -> bool {
        let before = self.rows.remove(id).unwrap_or_default();
        let mut row = before.clone();
        change(&mut row);
        let changed = row != before;
        if row != RowStatus::default() {
            self.rows.insert(id.to_string(), row);
        }
        changed
    }

    #[must_use]
    pub(super) fn shown(&self) -> Value {
        self.rows
            .iter()
            .map(|(id, row)| {
                let line = row.line.as_ref().map(|line| {
                    let button = line
                        .button
                        .as_ref()
                        .map(|button| json!({ "label": button.label, "verb": button.verb }));
                    json!({ "text": line.text, "needs_you": line.needs_you, "button": button })
                });
                let row = json!({ "stopped": row.stopped, "line": line });
                (id.clone(), row)
            })
            .collect()
    }
}
