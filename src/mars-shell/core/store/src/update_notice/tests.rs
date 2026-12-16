use std::cell::Cell;
use std::cell::RefCell;
use std::env;
use std::process;

use super::*;

const DAY: Duration = Duration::from_hours(24);
const POSTED: &str = "posted";
const URGENT: &str = "posted as urgent";
const WITHDRAWN: &str = "withdrawn";

struct FakeMachine {
    posted_file: PathBuf,
    upgraded: Cell<Option<SystemTime>>,
    pacman_runs: Cell<bool>,
    pacman_starts_while_lists_download: bool,
    waits: fn() -> Result<Waiting, UpdateNoticeError>,
    core: fn() -> Result<(), UpdateNoticeError>,
    told: RefCell<Vec<&'static str>>,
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
            waits: || Ok(Waiting::Update),
            core: || Ok(()),
            told: RefCell::default(),
        }
    }

    fn posted(self, days_ago: u32) -> FakeMachine {
        remembered(&self.posted_file, self.now() - days_ago * DAY, None).unwrap();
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

    fn waiting(&self) -> Result<Waiting, UpdateNoticeError> {
        if self.pacman_starts_while_lists_download {
            self.pacman_runs.set(true);
        }
        (self.waits)()
    }

    fn post(&self, urgent: bool) -> Result<(), UpdateNoticeError> {
        (self.core)()?;
        self.told
            .borrow_mut()
            .push(if urgent { URGENT } else { POSTED });
        Ok(())
    }

    fn withdraw(&self) -> Result<(), UpdateNoticeError> {
        (self.core)()?;
        self.told.borrow_mut().push(WITHDRAWN);
        Ok(())
    }
}

#[test]
fn a_waiting_update_is_told_once_a_week() {
    let machine = FakeMachine::new("weekly");
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    assert_eq!(*machine.told.borrow(), [POSTED]);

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
    assert_eq!(*machine.told.borrow(), [WITHDRAWN]);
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
    machine.waits = || Ok(Waiting::Nothing);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NothingWaiting);
    machine.waits = || Ok(Waiting::Update);
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

#[test]
fn a_time_in_the_future_never_silences_the_notice() {
    let machine = FakeMachine::new("future");
    remembered(&machine.posted_file, machine.now() + 400 * DAY, None).unwrap();
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
}

fn urgent(release: &str) -> Waiting {
    Waiting::Urgent {
        release: release.to_string(),
    }
}

#[test]
fn an_urgent_release_is_told_at_once_and_then_weekly() {
    let mut machine = FakeMachine::new("urgent").posted(1).upgraded(2);
    machine.waits = || Ok(urgent("2026.12.20"));
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
    machine.waits = || Ok(urgent("2026.12.22"));
    assert_eq!(machine.check().unwrap(), UpdateNotice::Posted);
    assert_eq!(*machine.told.borrow(), [URGENT, URGENT]);

    let mut machine = FakeMachine::new("urgent-while-pacman-runs");
    machine.waits = || Ok(urgent("2026.12.20"));
    machine.pacman_starts_while_lists_download = true;
    assert_eq!(machine.check().unwrap(), UpdateNotice::NotDue);
}

#[test]
fn a_release_is_urgent_for_machines_older_than_the_last_urgent_one() {
    let waiting = |installed: &str, provides: &str| {
        let installed = format!("%NAME%\nmars-system\n\n%VERSION%\n{installed}\n\n");
        let offered =
            format!("%NAME%\nmars-system\n\n%VERSION%\n2026.12.22-1\n\n%PROVIDES%\n{provides}\n\n");
        waiting_in(&PackageDbs::of_descs(
            &[("mars-system", &installed)],
            &[("mars-system", &offered)],
        ))
    };
    let urgent = "mars-urgent=2026.12.20";
    assert_eq!(
        waiting("2026.12.18-1", urgent),
        Waiting::Urgent {
            release: "2026.12.20".to_string()
        }
    );
    assert_eq!(waiting("2026.12.20-1", urgent), Waiting::Update);
    assert_eq!(waiting("2026.12.18-1", "something-else"), Waiting::Update);
    assert_eq!(waiting("2026.12.22-1", urgent), Waiting::Nothing);
}
