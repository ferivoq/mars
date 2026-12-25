use std::time::Duration;

use serde_json::Value;

use super::style::Style;
use super::style::visible;
use super::wording::counted;
use super::wording::names;
use super::wording::versions_line;
use crate::aur::AurUpdate;
use crate::pacman::PackageDbs;

const LAST_LINES_SHOWN: usize = 12;
const SECONDS_IN_A_MINUTE: u64 = 60;

pub(super) struct Ending {
    pub(super) lines: Vec<String>,
    pub(super) all_updated: bool,
}

#[must_use]
pub(super) fn told(
    style: Style,
    chosen: &[&AurUpdate],
    now: &PackageDbs,
    job: &Value,
    took: Duration,
) -> Ending {
    let mut updated = Vec::new();
    let mut stayed = Vec::new();
    for update in chosen {
        match version_now(update, now) {
            Some(version) if version != update.from => {
                updated.push(versions_line(&names(update), &update.from, version));
            }
            Some(_) | None => stayed.push(*update),
        }
    }
    let mut lines = Vec::new();
    if !updated.is_empty() {
        lines.push(style.done_line(&format!(
            "{} updated · {}",
            counted(updated.len()),
            time_taken(took)
        )));
        lines.extend(updated.iter().map(|line| style.detail_line(line)));
    }
    let error = &job["error"];
    if error.is_null() {
        for update in &stayed {
            lines.push(style.warning_line(&format!(
                "couldn't build {}, it stays at {}",
                names(update),
                visible(&update.from)
            )));
        }
    } else {
        lines.extend(failure(style, error, updated.is_empty()));
    }
    Ending {
        lines,
        all_updated: error.is_null() && stayed.is_empty(),
    }
}

fn version_now<'db>(update: &AurUpdate, now: &'db PackageDbs) -> Option<&'db str> {
    let package = update.packages.first()?;
    now.installed(package).map(|installed| installed.version)
}

fn failure(style: Style, error: &Value, nothing_updated: bool) -> Vec<String> {
    if error["code"] == "canceled" {
        let rest = if nothing_updated {
            "canceled, the apps stay as they are"
        } else {
            "canceled, the other apps stay as they are"
        };
        return vec![style.warning_line(rest)];
    }
    let reason = error["msg"].as_str().unwrap_or("Something went wrong.");
    let mut lines = vec![style.warning_line(&visible(reason))];
    let said: Vec<&str> = error["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|line| !line.trim().is_empty())
        .collect();
    let last = &said[said.len().saturating_sub(LAST_LINES_SHOWN)..];
    lines.extend(last.iter().map(|line| style.detail_line(&visible(line))));
    lines
}

fn time_taken(took: Duration) -> String {
    let seconds = took.as_secs();
    if seconds < SECONDS_IN_A_MINUTE {
        return format!("{seconds}s");
    }
    format!(
        "{}m{}s",
        seconds / SECONDS_IN_A_MINUTE,
        seconds % SECONDS_IN_A_MINUTE
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::wording::tests::update;
    use super::*;
    use crate::aur::ScriptChange;

    fn installed(tidechart: &str) -> PackageDbs {
        let notekeep = "%NAME%\nnotekeep-bin\n\n%VERSION%\n2.4.1\n";
        let tidechart = format!("%NAME%\ntidechart\n\n%VERSION%\n{tidechart}\n");
        PackageDbs::of_descs(
            &[
                ("notekeep-bin-2.4.1", notekeep),
                ("tidechart-0", tidechart.as_str()),
            ],
            &[],
        )
    }

    #[test]
    fn an_app_that_did_not_build_is_named_with_the_version_it_keeps() {
        let notekeep = update("notekeep-bin", "2.4.0", ScriptChange::Routine);
        let tidechart = update("tidechart", "0.9.2", ScriptChange::Routine);
        let ending = told(
            Style::Plain,
            &[&notekeep, &tidechart],
            &installed("0.9.2"),
            &json!({"error": null}),
            Duration::from_secs(86),
        );
        assert_eq!(
            ending.lines,
            [
                "  ✓ AUR  1 app updated · 1m26s",
                "      notekeep-bin               2.4.0 → 2.4.1",
                "  ! AUR  couldn't build tidechart, it stays at 0.9.2",
            ]
        );
        assert!(!ending.all_updated);
    }

    #[test]
    fn a_failed_job_gives_its_reason_and_last_lines() {
        let tidechart = update("tidechart", "0.9.2", ScriptChange::Routine);
        let job = json!({"error": {
            "code": "no_space",
            "msg": "There isn't enough free space on the disk.",
            "lines": ["", "error: disk\u{1b}[31m full"],
        }});
        let ending = told(
            Style::Plain,
            &[&tidechart],
            &installed("0.9.2"),
            &job,
            Duration::from_secs(3),
        );
        assert_eq!(
            ending.lines,
            [
                "  ! AUR  There isn't enough free space on the disk.",
                "      error: disk\\u{1b}[31m full",
            ]
        );
    }

    #[test]
    fn a_cancel_after_one_app_says_the_others_stay() {
        let notekeep = update("notekeep-bin", "2.4.0", ScriptChange::Routine);
        let tidechart = update("tidechart", "0.9.2", ScriptChange::Routine);
        let ending = told(
            Style::Plain,
            &[&notekeep, &tidechart],
            &installed("0.9.2"),
            &json!({"error": {"code": "canceled", "msg": "Canceled.", "lines": []}}),
            Duration::from_secs(26),
        );
        assert_eq!(ending.lines[0], "  ✓ AUR  1 app updated · 26s");
        assert_eq!(
            ending.lines[2],
            "  ! AUR  canceled, the other apps stay as they are"
        );
    }
}
