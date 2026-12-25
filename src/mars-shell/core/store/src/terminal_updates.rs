use std::process::ExitCode;
use std::thread;

use serde_json::Value;
use serde_json::json;
use thiserror::Error;

use crate::aur;
use crate::aur::AurUpdate;
use crate::aur::AurWaiting;
use crate::aur::RpcError;
use crate::live;
use crate::pacman::PackageDbs;
use crate::pacman::PackageDbsError;
use answers::Showing;
use style::Style;
use terminal::Event;
use terminal::Terminal;
use update_job::JobEnd;

mod answers;
mod ending;
mod style;
mod terminal;
mod update_job;
mod wording;

#[derive(Debug, Error)]
enum CheckError {
    #[error("reading the installed packages: {0}")]
    Packages(#[from] PackageDbsError),
    #[error(transparent)]
    Aur(#[from] RpcError),
    #[error("the check stopped early")]
    Stopped,
}

pub(crate) fn run() -> ExitCode {
    if !terminal::is_interactive() {
        return listed_only();
    }
    let mut terminal = match Terminal::taken() {
        Ok(terminal) => terminal,
        Err(error) => {
            log::warn!("listening for Ctrl+C: {error}");
            return listed_only();
        }
    };
    match checked(&mut terminal) {
        Some(Ok(waiting)) => updated(&mut terminal, &waiting),
        Some(Err(error)) => check_failed(Style::Colored, &error),
        None => {
            nothing_updated();
            ExitCode::SUCCESS
        }
    }
}

fn waiting_now() -> Result<AurWaiting, CheckError> {
    let db_folder = live::pacman_db_folder();
    let packages = PackageDbs::read(&db_folder)?;
    Ok(aur::waiting(&packages, &db_folder)?)
}

fn listed_only() -> ExitCode {
    let waiting = match waiting_now() {
        Ok(waiting) => waiting,
        Err(error) => return check_failed(Style::Plain, &error),
    };
    if has_something(&waiting) {
        let mut lines = wording::listed(Style::Plain, &waiting.updates, &waiting.unread);
        if !waiting.updates.is_empty() {
            lines.push("  Run update in a terminal to update them".to_string());
        }
        terminal::print_lines(&lines);
    }
    ExitCode::SUCCESS
}

fn checked(terminal: &mut Terminal) -> Option<Result<AurWaiting, CheckError>> {
    let checking = thread::spawn(waiting_now);
    while !checking.is_finished() {
        terminal.spin("Checking the AUR", "");
        if let Some(Event::Interrupted) = terminal.event_within_a_frame() {
            terminal::spinner_cleared();
            return None;
        }
    }
    terminal::spinner_cleared();
    Some(checking.join().unwrap_or(Err(CheckError::Stopped)))
}

fn check_failed(style: Style, error: &CheckError) -> ExitCode {
    log::warn!("checking the AUR: {error}");
    let reason = match error {
        CheckError::Aur(RpcError::Offline(_)) => {
            "couldn't reach the AUR, its apps stay as they are"
        }
        CheckError::Aur(_) | CheckError::Packages(_) | CheckError::Stopped => {
            "couldn't check the AUR, its apps stay as they are"
        }
    };
    terminal::print_lines(&[style.warning_line(reason)]);
    ExitCode::FAILURE
}

fn has_something(waiting: &AurWaiting) -> bool {
    !waiting.updates.is_empty() || !waiting.unread.is_empty()
}

fn updated(terminal: &mut Terminal, waiting: &AurWaiting) -> ExitCode {
    if !has_something(waiting) {
        return ExitCode::SUCCESS;
    }
    terminal::print_lines(&wording::listed(
        Style::Colored,
        &waiting.updates,
        &waiting.unread,
    ));
    if waiting.updates.is_empty() {
        return ExitCode::SUCCESS;
    }
    let chosen = chosen(
        &waiting.updates,
        |question, hint| terminal.answer(question, hint),
        terminal::print_lines,
    );
    if chosen.is_empty() {
        nothing_updated();
        return ExitCode::SUCCESS;
    }
    built(terminal, &chosen)
}

fn chosen(
    updates: &[AurUpdate],
    mut asked: impl FnMut(&str, &str) -> Option<String>,
    print: impl Fn(&[String]),
) -> Vec<&AurUpdate> {
    let hint = "[N]one [A]ll or numbers, q to leave them";
    let shown = loop {
        let Some(answer) = asked("Show what changed?", hint) else {
            return Vec::new();
        };
        match answers::to_show(&answer, updates.len()) {
            Some(Showing::These(shown)) => break shown,
            Some(Showing::LeaveAll) => return Vec::new(),
            None => {}
        }
    };
    if shown.is_empty() {
        return updates.iter().collect();
    }
    for (number, update) in (1..).zip(updates) {
        if shown.contains(&number) {
            print(&wording::changes(Style::Colored, update));
        }
    }
    print(&[String::new()]);
    let (question, hint) = if updates.len() == 1 {
        ("Update it?", "[Y/n]")
    } else {
        ("Update them?", "[Y/n] or numbers to leave out")
    };
    let wanted = loop {
        let Some(answer) = asked(question, hint) else {
            return Vec::new();
        };
        if let Some(numbers) = answers::to_update(&answer, updates.len()) {
            break numbers;
        }
    };
    let wanted: Vec<&str> = (1..)
        .zip(updates)
        .filter(|(number, _)| wanted.contains(number))
        .map(|(_, update)| update.base.as_str())
        .collect();
    let offered: Vec<&AurUpdate> = updates.iter().collect();
    let choice = aur::choice(&offered, |update| wanted.contains(&update.base.as_str()));
    let left_out_too: Vec<String> = choice
        .left_out_too
        .iter()
        .map(|left_out| wording::left_out_too(Style::Colored, left_out))
        .collect();
    if !left_out_too.is_empty() {
        print(&left_out_too);
    }
    choice.chosen
}

fn built(terminal: &mut Terminal, chosen: &[&AurUpdate]) -> ExitCode {
    terminal::print_lines(&[String::new()]);
    let arguments = aur::helper_arguments(chosen, false);
    let end = match update_job::ran(terminal, &arguments, &plan_of(chosen)) {
        Ok(end) => end,
        Err(error) => {
            log::warn!("updating apps from the AUR: {error}");
            return warned("couldn't start the update, the apps stay as they are");
        }
    };
    let (job, took) = match end {
        JobEnd::NotSetUp => {
            return warned("nothing updated, the Store isn't set up on this computer yet");
        }
        JobEnd::CanceledWaiting => {
            nothing_updated();
            return ExitCode::SUCCESS;
        }
        JobEnd::NotAllowed => {
            return warned(
                "nothing updated: the password wasn't given, or this account can't use sudo",
            );
        }
        JobEnd::Ended { job, took } => (job, took),
    };
    let now = match PackageDbs::read(&live::pacman_db_folder()) {
        Ok(now) => now,
        Err(error) => {
            log::warn!("reading the installed packages: {error}");
            return warned("the update ended, but the installed packages can't be read");
        }
    };
    let ending = ending::told(Style::Colored, chosen, &now, &job, took);
    terminal::print_lines(&ending.lines);
    if ending.all_updated {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn plan_of(chosen: &[&AurUpdate]) -> Value {
    let builds: Vec<Value> = chosen
        .iter()
        .flat_map(|update| &update.plan.builds)
        .map(|build| json!({"base": build.base}))
        .collect();
    let names: Vec<Value> = chosen
        .iter()
        .map(|update| json!({"base": update.base, "name": wording::names(update)}))
        .collect();
    json!({"kind": "update_all", "aur": builds, "aur_updates": names})
}

fn nothing_updated() {
    terminal::print_lines(&[
        Style::Colored.warning_line("nothing updated, the apps stay as they are")
    ]);
}

fn warned(reason: &str) -> ExitCode {
    terminal::print_lines(&[Style::Colored.warning_line(reason)]);
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::wording::tests::update;
    use super::*;
    use crate::aur::AlsoBuilt;
    use crate::aur::ScriptChange;

    fn updates() -> [AurUpdate; 3] {
        let mut tidechart = update("tidechart", "0.9.2", ScriptChange::Routine);
        tidechart.also_builds.push(AlsoBuilt {
            base: "libtide".to_string(),
            packages: vec!["libtide".to_string()],
            maintainer: None,
            commit: "1".repeat(40),
            to: "2.4.1".to_string(),
            change: ScriptChange::NewInstallScript,
            files: Vec::new(),
            is_update: true,
        });
        [
            update("libtide", "1.0", ScriptChange::NewInstallScript),
            update("notekeep-bin", "2.4.0", ScriptChange::BuildScriptChanged),
            tidechart,
        ]
    }

    fn choosing(answers: &[&str]) -> (Vec<String>, String) {
        let updates = updates();
        let mut answers = answers.iter();
        let printed = RefCell::new(String::new());
        let chosen = chosen(
            &updates,
            |_, _| answers.next().map(ToString::to_string),
            |lines| printed.borrow_mut().push_str(&lines.join("\n")),
        );
        assert!(answers.next().is_none(), "it asked too few questions");
        let bases = chosen.iter().map(|update| update.base.clone()).collect();
        (bases, printed.into_inner())
    }

    #[test]
    fn enter_shows_nothing_and_updates_all_marked_ones_too() {
        let all = ["libtide", "notekeep-bin", "tidechart"];
        let (at_once, printed) = choosing(&["\n"]);
        assert_eq!(at_once, all);
        assert_eq!(printed, "");
        let (after_showing, shown) = choosing(&["a", "\n"]);
        assert_eq!(after_showing, all);
        assert!(shown.contains("notekeep-bin"));
    }

    #[test]
    fn no_answer_or_a_refusal_at_either_question_updates_nothing() {
        for answers in [&[][..], &["q"], &["1"], &["1", "n"], &["all", "1-3"]] {
            assert!(choosing(answers).0.is_empty(), "{answers:?}");
        }
    }

    #[test]
    fn an_answer_that_is_not_understood_asks_again() {
        let (chosen, _) = choosing(&["what", "2", "maybe", "2"]);
        assert_eq!(chosen, ["libtide", "tidechart"]);
    }

    #[test]
    fn leaving_an_update_out_leaves_out_the_one_that_builds_it_and_says_so() {
        let (chosen, printed) = choosing(&["2", "1"]);
        assert_eq!(chosen, ["notekeep-bin"]);
        assert!(printed.contains("tidechart is left out too, it needs the new libtide"));
    }
}
