use std::cell::Cell;
use std::cell::RefCell;
use std::env;
use std::process;

use super::*;

const DAY: Duration = Duration::from_hours(24);

struct FakeMachine {
    posted_file: PathBuf,
    upgraded: Cell<Option<SystemTime>>,
    pacman_runs: Cell<bool>,
    pacman_starts_while_lists_download: bool,
    waits: fn() -> Result<bool, UpdateNoticeError>,
    core: fn() -> Result<(), UpdateNoticeError>,
    told: RefCell<Vec<String>>,
}

impl FakeMachine {
    fn new(test: &str) -> FakeMachine {
        let posted_file =
            env::temp_dir().join(format!("mars-update-notice-{}-{test}", process::id()));
        fs::remove_file(&posted_file).ok();
        FakeMachine {
            posted_file,
            upgraded: Cell::new(None),
            pacman_runs: Cell::new(false),
            pacman_starts_while_lists_download: false,
            waits: || Ok(true),
            core: || Ok(()),
            told: RefCell::default(),
        }
    }

    fn posted(self, days_ago: u32) -> FakeMachine {
        remembered(&self.posted_file, self.now() - days_ago * DAY).unwrap();
        self
    }

    fn upgraded(self, days_ago: u32) -> FakeMachine {
        self.upgraded.set(Some(self.now() - days_ago * DAY));
        self
    }

    fn check(&self) -> Result<UpdateNotice, UpdateNoticeError> {
        checked_on(self, &self.posted_file)
    }
}

impl Drop for FakeMachine {
    fn drop(&mut self) {
        fs::remove_file(&self.posted_file).ok();
    }
}

impl Machine for FakeMachine {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + 1000 * DAY
    }

    fn last_upgrade(&self) -> Option<SystemTime> {
        self.upgraded.get()
    }

    fn pacman_is_running(&self) -> bool {
        self.pacman_runs.get()
    }

    fn update_waits(&self) -> Result<bool, UpdateNoticeError> {
        self.pacman_runs
            .set(self.pacman_starts_while_lists_download);
        (self.waits)()
    }

    fn tell_core(&self, verb: &str) -> Result<(), UpdateNoticeError> {
        (self.core)()?;
        self.told.borrow_mut().push(verb.to_string());
        Ok(())
    }
}

#[test]
fn a_waiting_update_is_told_once_a_week() {
    let machine = FakeMachine::new("weekly");
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [WAITING]);

    let machine = FakeMachine::new("week-later").posted(7).upgraded(8);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn nothing_is_told_within_a_week_of_an_update() {
    let machine = FakeMachine::new("just-updated").upgraded(6);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert!(machine.told.borrow().is_empty());
}

#[test]
fn a_notice_is_withdrawn_once_the_system_was_updated() {
    let machine = FakeMachine::new("withdrawn").posted(3).upgraded(1);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [DONE]);
}

#[test]
fn nothing_is_told_while_pacman_runs() {
    let machine = FakeMachine::new("pacman-runs");
    machine.pacman_runs.set(true);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);

    let mut machine = FakeMachine::new("pacman-starts");
    machine.pacman_starts_while_lists_download = true;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert!(machine.told.borrow().is_empty());
}

#[test]
fn only_a_notice_that_core_posted_is_remembered() {
    let no_core = || Err(UpdateNoticeError::NoCore(io::ErrorKind::NotFound.into()));
    let mut machine = FakeMachine::new("no-core");
    machine.core = no_core;
    assert_eq!(machine.check().unwrap_err().exit(), CheckExit::Success);
    machine.core = || Ok(());
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn offline_and_nothing_waiting_are_asked_again_at_the_next_check() {
    let mut machine = FakeMachine::new("asked-again");
    machine.waits = || Err(SyncError::Offline.into());
    assert_eq!(machine.check().unwrap_err().exit(), CheckExit::Success);
    machine.waits = || Ok(false);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    machine.waits = || Ok(true);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn a_time_in_the_future_never_silences_the_notice() {
    let machine = FakeMachine::new("future");
    remembered(&machine.posted_file, machine.now() + 400 * DAY).unwrap();
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}
