use std::fs::File;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::process::Child;
use std::process::ChildStdin;
use std::process::ChildStdout;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use serde_json::Value;

use super::style::visible;
use super::terminal;
use super::terminal::Event;
use super::terminal::Terminal;
use crate::job::HelperLine;
use crate::job::Progress;
use crate::job::mars_lock;

const SUDO: &str = "sudo";
const HELPER: &str = "/usr/lib/mars/root/store-helper";
const PASSWORD_PROMPT: &str = "  \x1b[1mPassword for %u:\x1b[0m ";
const NOT_ALLOWED_EXIT: i32 = 1;
const CANCEL_LINE: &[u8] = b"cancel\n";
const BUILD_PREFIX: &str = "build: ";

pub(super) enum JobEnd {
    NotSetUp,
    CanceledWaiting,
    NotAllowed,
    Ended { job: Value, took: Duration },
}

struct Following<'terminal> {
    terminal: &'terminal mut Terminal,
    input: ChildStdin,
    progress: Progress,
    latest: String,
    started: Option<Instant>,
    interrupted: bool,
}

pub(super) fn ran(
    terminal: &mut Terminal,
    arguments: &[String],
    plan: &Value,
) -> io::Result<JobEnd> {
    let lock = match mars_lock::opened() {
        Ok(lock) => lock,
        Err(error) => {
            log::warn!("opening {}: {error}", mars_lock::MARS_LOCK);
            return Ok(JobEnd::NotSetUp);
        }
    };
    if !waited_for_other_jobs(terminal, &lock)? {
        return Ok(JobEnd::CanceledWaiting);
    }
    terminal::cursor_shown();
    followed(terminal, sudo_call(arguments), plan)
}

fn sudo_call(arguments: &[String]) -> Command {
    let mut command = Command::new(SUDO);
    command
        .args(["-k", "-p", PASSWORD_PROMPT, "--", HELPER])
        .args(arguments);
    command
}

fn followed(terminal: &mut Terminal, mut command: Command, plan: &Value) -> io::Result<JobEnd> {
    let mut helper = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = helper.stdin.take().expect("the helper's stdin is piped");
    let output = helper.stdout.take().expect("the helper's stdout is piped");
    let events = terminal.event_sender();
    let reader = thread::Builder::new()
        .name("helper-lines".to_string())
        .spawn(move || lines_forwarded(output, &events));
    if let Err(error) = reader {
        helper.wait()?;
        return Err(error);
    }
    let following = Following {
        terminal,
        input,
        progress: Progress::for_plan("update-aur".to_string(), plan),
        latest: String::new(),
        started: None,
        interrupted: false,
    };
    following.until_end(&mut helper)
}

fn waited_for_other_jobs(terminal: &mut Terminal, lock: &File) -> io::Result<bool> {
    while !mars_lock::taken(lock)? {
        terminal.spin("Waiting for the Store to finish", "");
        if let Some(Event::Interrupted) = terminal.event_within_a_frame() {
            terminal::spinner_cleared();
            return Ok(false);
        }
    }
    terminal::spinner_cleared();
    Ok(true)
}

fn lines_forwarded(output: ChildStdout, events: &Sender<Event>) {
    for line in BufReader::new(output).split(b'\n') {
        let line = match line {
            Ok(line) => String::from_utf8_lossy(&line).into_owned(),
            Err(error) => {
                log::warn!("reading {HELPER}: {error}");
                break;
            }
        };
        if events.send(Event::HelperSaid(line)).is_err() {
            return;
        }
    }
    events.send(Event::HelperEnded).ok();
}

impl Following<'_> {
    fn until_end(mut self, helper: &mut Child) -> io::Result<JobEnd> {
        loop {
            match self.terminal.event_within_a_frame() {
                Some(Event::HelperSaid(line)) => self.heard(&line),
                Some(Event::HelperEnded) => break,
                Some(Event::Interrupted) => self.cancel_asked(),
                Some(Event::Answered(_)) | None => {}
            }
            if self.started.is_some() {
                let title = self.title();
                self.terminal.spin(&title, &self.latest);
            }
        }
        let exit = helper.wait()?;
        let Some(started) = self.started else {
            if self.interrupted || exit.code() == Some(NOT_ALLOWED_EXIT) {
                return Ok(JobEnd::NotAllowed);
            }
            log::warn!("{HELPER} never started: {exit}");
            self.progress.helper_exited(None);
            return Ok(JobEnd::Ended {
                job: self.progress.to_json(),
                took: Duration::ZERO,
            });
        };
        terminal::spinner_cleared();
        let has_ended = !self.progress.to_json()["ended"].is_null();
        if self.interrupted && !has_ended && !self.progress.changed_system() {
            self.progress.canceled_before_helper();
        }
        self.progress.helper_exited(None);
        Ok(JobEnd::Ended {
            job: self.progress.to_json(),
            took: started.elapsed(),
        })
    }

    fn heard(&mut self, line: &str) {
        let Some(heard) = HelperLine::parsed(line) else {
            log::info!("{HELPER} said: {line}");
            return;
        };
        if let HelperLine::Started = heard {
            self.started = Some(Instant::now());
            terminal::password_line_cleared();
        }
        if let HelperLine::Log(text) = &heard {
            log::info!("{text}");
            let text = text.strip_prefix(BUILD_PREFIX).unwrap_or(text).trim();
            if !text.is_empty() {
                self.latest = visible(text);
            }
        }
        self.progress.heard(heard);
    }

    fn cancel_asked(&mut self) {
        self.interrupted = true;
        if let Err(error) = self.input.write_all(CANCEL_LINE) {
            log::warn!("canceling: {error}");
        }
    }

    fn title(&self) -> String {
        if self.interrupted {
            return "Stopping as soon as it's safe".to_string();
        }
        title(&self.progress.to_json())
    }
}

fn title(job: &Value) -> String {
    let package = job["step"]["package"].as_str().map(visible);
    match (job["stage"].as_str(), package) {
        (Some("download"), _) => "Downloading what the builds need".to_string(),
        (Some("build"), Some(package)) => format!("Building {package}"),
        (Some("build"), None) => "Building the apps".to_string(),
        (Some("install"), Some(package)) => format!("Installing {package}"),
        (Some("install"), None) => "Installing the apps".to_string(),
        (Some("remove"), _) => "Removing what only the builds needed".to_string(),
        _ => "Updating apps from the AUR".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const STARTED: &str = r#"echo '{"started": true}'; "#;

    fn ended(terminal: &mut Terminal, script: &str) -> JobEnd {
        let mut helper = Command::new("sh");
        helper.args(["-c", script]);
        let plan = json!({
            "kind": "update_all",
            "aur": [{"base": "tidechart"}],
            "aur_updates": [{"base": "tidechart", "name": "tidechart"}],
        });
        followed(terminal, helper, &plan).unwrap()
    }

    fn job(end: JobEnd) -> Value {
        match end {
            JobEnd::Ended { job, .. } => job,
            JobEnd::NotSetUp | JobEnd::CanceledWaiting | JobEnd::NotAllowed => {
                panic!("the job never ran")
            }
        }
    }

    #[test]
    fn sudo_asks_for_the_password_whatever_it_remembers_and_runs_only_the_helper() {
        let arguments = ["update-built", "tool@abc/tool"].map(String::from);
        let call = sudo_call(&arguments);
        assert_eq!(call.get_program(), "sudo");
        let given: Vec<&str> = call.get_args().map(|text| text.to_str().unwrap()).collect();
        assert_eq!(
            given,
            [
                "-k",
                "-p",
                PASSWORD_PROMPT,
                "--",
                "/usr/lib/mars/root/store-helper",
                "update-built",
                "tool@abc/tool",
            ]
        );
    }

    #[test]
    fn a_job_that_ends_well_has_no_error_and_names_what_was_not_built() {
        let mut terminal = Terminal::without_interrupts();
        let done = r#"echo '{"done": {"unchanged": false, "not_built": ["tidechart"]}}'"#;
        let job = job(ended(&mut terminal, &format!("{STARTED}{done}")));
        assert!(job["error"].is_null(), "{job}");
        assert!(!job["ended"].is_null(), "{job}");
    }

    #[test]
    fn sudo_refusing_before_the_helper_starts_is_told_apart_from_a_helper_that_broke() {
        let mut terminal = Terminal::without_interrupts();
        assert!(matches!(ended(&mut terminal, "exit 1"), JobEnd::NotAllowed));
        let broken = job(ended(&mut terminal, "exit 127"));
        assert!(!broken["error"].is_null(), "{broken}");
        let cut_off = job(ended(&mut terminal, &format!("{STARTED}exit 1")));
        assert!(!cut_off["error"].is_null(), "{cut_off}");
    }

    #[test]
    fn ctrl_c_asks_the_helper_to_cancel_and_waits_for_its_end() {
        let mut terminal = Terminal::without_interrupts();
        terminal.event_sender().send(Event::Interrupted).unwrap();
        let canceled = r#"read -r asked; [ "$asked" = cancel ] || exit 1
            echo '{"failed": {"code": "canceled", "msg": "Canceled.", "unchanged": true}}'"#;
        let job = job(ended(&mut terminal, &format!("{STARTED}{canceled}")));
        assert_eq!(job["error"]["code"], "canceled", "{job}");
    }

    #[test]
    fn the_spinner_names_what_is_building() {
        let building = json!({"stage": "build", "step": {"n": 1, "of": 2, "package": "tidechart"}});
        assert_eq!(title(&building), "Building tidechart");
        let unnamed = json!({"stage": "build", "step": null});
        assert_eq!(title(&unnamed), "Building the apps");
        let plan = json!({"stage": "plan", "step": null});
        assert_eq!(title(&plan), "Updating apps from the AUR");
    }
}
