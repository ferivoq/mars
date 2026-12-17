use serde_json::{Value, json};

use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{BAR_END, BAR_START, Entry};

use super::places::{LOGO, WORKSPACES};

pub(super) const ITEMS: &str = "items";
const START: &[&str] = &["claude", "calendar", "media"];
const END: &[&str] = &[
    "privacy",
    "recording",
    "inbox",
    "fileops",
    "devices",
    "vpn",
    "wifi",
    "sound",
    "bluetooth",
    "cpu",
    "power",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Start,
    End,
}

impl Run {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Run::Start => BAR_START,
            Run::End => BAR_END,
        }
    }

    #[must_use]
    pub fn from_word(word: &str) -> Option<Run> {
        [Run::Start, Run::End]
            .into_iter()
            .find(|run| run.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionItem {
    pub id: String,
    pub run: Run,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ItemRuns {
    start: Vec<String>,
    end: Vec<String>,
}

#[cfg(test)]
impl Default for ItemRuns {
    fn default() -> ItemRuns {
        ItemRuns::defaults(&[])
    }
}

impl ItemRuns {
    #[must_use]
    pub(super) fn defaults(extension_items: &[ExtensionItem]) -> ItemRuns {
        let built_in =
            |id: &str| [LOGO, WORKSPACES].contains(&id) || START.contains(&id) || END.contains(&id);
        for clashing in extension_items.iter().filter(|item| built_in(&item.id)) {
            log::warn!(
                "extension {} has no bar item: the bar has one by that id",
                clashing.id
            );
        }
        let run = |run: Run, built_ins: &[&str]| -> Vec<String> {
            extension_items
                .iter()
                .filter(|item| item.run == run && !built_in(&item.id))
                .map(|item| item.id.clone())
                .chain(built_ins.iter().map(ToString::to_string))
                .collect()
        };
        ItemRuns {
            start: run(Run::Start, START),
            end: run(Run::End, END),
        }
    }

    #[must_use]
    pub(super) fn in_effect(&self, start: &[String], end: &[String]) -> ItemRuns {
        let mut taken = Vec::new();
        let mut start = self.kept(start, &mut taken);
        let mut end = self.kept(end, &mut taken);
        start.extend(self.start.iter().filter(|id| !taken.contains(id)).cloned());
        end.extend(self.end.iter().filter(|id| !taken.contains(id)).cloned());
        ItemRuns { start, end }
    }

    pub(super) fn entries(&self, asked: &Value) -> Result<[(&'static str, Entry); 2], CmdError> {
        let runs = self.asked(asked).ok_or_else(|| {
            CmdError::bad_request(format!(
                "{ITEMS}: {{{BAR_START}, {BAR_END}}}, lists holding every item id once"
            ))
        })?;
        if runs == *self {
            return Ok([(BAR_START, Entry::Absent), (BAR_END, Entry::Absent)]);
        }
        Ok([
            (BAR_START, Entry::Texts(runs.start)),
            (BAR_END, Entry::Texts(runs.end)),
        ])
    }

    #[must_use]
    fn asked(&self, asked: &Value) -> Option<ItemRuns> {
        let run = |key: &str| -> Option<Vec<String>> {
            asked
                .get(key)?
                .as_array()?
                .iter()
                .map(|id| id.as_str().filter(|id| self.knows(id)).map(str::to_string))
                .collect()
        };
        let runs = ItemRuns {
            start: run(BAR_START)?,
            end: run(BAR_END)?,
        };
        let mut asked_ids = runs.together();
        let mut every_id = self.together();
        asked_ids.sort_unstable();
        every_id.sort_unstable();
        (asked_ids == every_id).then_some(runs)
    }

    #[must_use]
    pub(super) fn start(&self) -> &[String] {
        &self.start
    }

    #[must_use]
    pub(super) fn end(&self) -> &[String] {
        &self.end
    }

    #[must_use]
    pub(super) fn together(&self) -> Vec<String> {
        [self.start.as_slice(), self.end.as_slice()].concat()
    }

    #[must_use]
    pub(super) fn shown(&self) -> Value {
        json!({"start": self.start, "end": self.end})
    }

    #[must_use]
    fn knows(&self, id: &str) -> bool {
        self.start.iter().chain(&self.end).any(|known| known == id)
    }

    #[must_use]
    fn kept(&self, saved: &[String], taken: &mut Vec<String>) -> Vec<String> {
        let mut run = Vec::new();
        for id in saved.iter().filter(|id| self.knows(id)) {
            if !taken.contains(id) {
                taken.push(id.clone());
                run.push(id.clone());
            }
        }
        run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(ids: &[&str]) -> Vec<String> {
        ids.iter().map(ToString::to_string).collect()
    }

    fn runs(start: &[&str], end: &[&str]) -> ItemRuns {
        ItemRuns {
            start: saved(start),
            end: saved(end),
        }
    }

    fn assert_read_as<const N: usize>(table: [(&[&str], &[&str], ItemRuns); N]) {
        for (start, end, wanted) in table {
            assert_eq!(
                ItemRuns::default().in_effect(&saved(start), &saved(end)),
                wanted,
                "{start:?} {end:?}"
            );
        }
    }

    #[test]
    fn a_saved_order_keeps_its_items_and_the_rest_come_in_their_default_place() {
        assert_read_as([
            (&[], &[], ItemRuns::default()),
            (
                &["media", "claude", "calendar"],
                &[],
                runs(&["media", "claude", "calendar"], END),
            ),
            (
                &["power"],
                &[],
                runs(
                    &["power", "claude", "calendar", "media"],
                    &END[..END.len() - 1],
                ),
            ),
            (
                &[],
                &["media", "power", "cpu"],
                runs(
                    &["claude", "calendar"],
                    &[
                        "media",
                        "power",
                        "cpu",
                        "privacy",
                        "recording",
                        "inbox",
                        "fileops",
                        "devices",
                        "vpn",
                        "wifi",
                        "sound",
                        "bluetooth",
                    ],
                ),
            ),
        ]);
    }

    #[test]
    fn a_saved_order_never_loses_an_item_or_shows_one_twice() {
        let every: Vec<&str> = [START, END].concat();
        assert_read_as([
            (
                &["comet", "media", "workspaces", "notifications", "claude"],
                &["calendar"],
                runs(
                    &["media", "claude"],
                    &[["calendar"].as_slice(), END].concat(),
                ),
            ),
            (
                &["media", "media", "wifi"],
                &["wifi", "media", "claude"],
                runs(
                    &["media", "wifi", "calendar"],
                    &[
                        "claude",
                        "privacy",
                        "recording",
                        "inbox",
                        "fileops",
                        "devices",
                        "vpn",
                        "sound",
                        "bluetooth",
                        "cpu",
                        "power",
                    ],
                ),
            ),
            (&[], &every, runs(&[], &every)),
        ]);
    }

    #[test]
    fn an_order_is_taken_only_when_it_holds_every_item_once() {
        let every: Vec<&str> = [START, END].concat();
        let reversed: Vec<&str> = every.iter().rev().copied().collect();
        for (start, end) in [
            (json!(START), json!(END)),
            (json!([]), json!(every)),
            (json!(reversed), json!([])),
            (json!(["power"]), json!(every[..every.len() - 1])),
        ] {
            let asked = json!({"start": start, "end": end});
            assert!(ItemRuns::default().entries(&asked).is_ok(), "{asked}");
        }
        let without_power = &every[..every.len() - 1];
        for wrong in [
            json!({}),
            json!({"start": START}),
            json!({"end": every}),
            json!({"start": [], "end": without_power}),
            json!({"start": ["power"], "end": every}),
            json!({"start": ["comet"], "end": every}),
            json!({"start": ["notifications"], "end": every}),
            json!({"start": ["workspaces"], "end": every}),
            json!({"start": [1], "end": every}),
            json!({"start": "claude", "end": every}),
            json!({"start": [], "end": null}),
            json!([START, END]),
        ] {
            assert_eq!(
                ItemRuns::default().entries(&wrong).unwrap_err().code,
                "bad_request",
                "{wrong}"
            );
        }
    }

    #[test]
    fn the_default_order_is_saved_as_no_order() {
        let defaults = ItemRuns::default();
        let asked = json!({"start": defaults.start(), "end": defaults.end()});
        assert_eq!(
            ItemRuns::default().entries(&asked).unwrap(),
            [(BAR_START, Entry::Absent), (BAR_END, Entry::Absent)]
        );
    }

    #[test]
    fn a_taken_order_is_saved_as_asked() {
        let asked = json!({"start": ["media"], "end": ["power", "claude", "calendar", "privacy", "recording",
            "inbox", "fileops", "devices", "vpn", "wifi", "sound", "bluetooth", "cpu"]});
        assert_eq!(
            ItemRuns::default().entries(&asked).unwrap(),
            [
                (BAR_START, Entry::Texts(saved(&["media"]))),
                (
                    BAR_END,
                    Entry::Texts(saved(&[
                        "power",
                        "claude",
                        "calendar",
                        "privacy",
                        "recording",
                        "inbox",
                        "fileops",
                        "devices",
                        "vpn",
                        "wifi",
                        "sound",
                        "bluetooth",
                        "cpu"
                    ]))
                )
            ]
        );
    }

    #[test]
    fn an_extension_item_comes_first_in_its_run_and_a_clashing_one_is_left_out() {
        let item = |id: &str, run| ExtensionItem { id: id.into(), run };
        let defaults = ItemRuns::defaults(&[
            item("whatsapp", Run::End),
            item("notes", Run::Start),
            item("wifi", Run::Start),
            item("workspaces", Run::End),
        ]);
        assert_eq!(defaults.start(), [&["notes"], START].concat());
        assert_eq!(defaults.end(), [&["whatsapp"], END].concat());
        let read = defaults.in_effect(&saved(&["whatsapp"]), &[]);
        assert_eq!(read.start(), [&["whatsapp", "notes"], START].concat());
        assert_eq!(read.end(), END);
        let every = defaults.together();
        assert!(
            defaults
                .entries(&json!({"start": [], "end": every}))
                .is_ok()
        );
        let without_notes: Vec<&String> = every.iter().filter(|id| *id != "notes").collect();
        assert!(
            defaults
                .entries(&json!({"start": [], "end": without_notes}))
                .is_err()
        );
    }

    #[test]
    fn the_topic_shows_both_runs() {
        assert_eq!(
            ItemRuns::default().shown(),
            json!({"start": START, "end": END})
        );
    }
}
