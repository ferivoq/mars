use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use tokio::process::Command as AsyncCommand;
use tokio::task;
use tokio::time;

use super::arranging::{Arranged, Arranging, Lighting, NotApplied};
use super::layout_file::Lid as ShutWithOthers;
use super::rules::Lid;
use crate::hub::Hub;
use crate::modules::hypr::socket;
use crate::modules::idle::{self, ShutAlone};
use crate::options::Profile;
use crate::util::kept_awake;
use crate::util::{remove_if_present, spawn_detached};

const ACPI_CATCHES_UP: Duration = Duration::from_millis(200);
const SLEEP_PROGRAM: &str = "mars-sleep";
const LOGINCTL: &str = "loginctl";
const LOCK_SESSION: &str = "lock-session";
const SCREEN_OFF: &str = r#"hl.dsp.dpms({ action = "off" })"#;
const SCREEN_ON: &str = r#"hl.dsp.dpms({ action = "on" })"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShutLid {
    OthersCarryOn,
    KeptAwake,
    Sleep,
    LockAndDark,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenedLid {
    AwakeEnds,
    ScreenOn,
    Nothing,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Around {
    pub others_lit: bool,
    pub with_others: ShutWithOthers,
    pub alone: ShutAlone,
    pub kept_awake: bool,
}

#[must_use]
pub(super) fn shut_lid_does(around: Around) -> ShutLid {
    if around.others_lit && around.with_others == ShutWithOthers::Keep {
        return ShutLid::OthersCarryOn;
    }
    if around.kept_awake {
        return ShutLid::KeptAwake;
    }
    if around.others_lit {
        return ShutLid::Sleep;
    }
    match around.alone {
        ShutAlone::Sleep => ShutLid::Sleep,
        ShutAlone::Lock => ShutLid::LockAndDark,
        ShutAlone::Nothing => ShutLid::Dark,
    }
}

#[must_use]
pub(super) fn opened_lid_does(lid_awake: bool, alone: ShutAlone) -> OpenedLid {
    if lid_awake {
        OpenedLid::AwakeEnds
    } else if alone == ShutAlone::Sleep {
        OpenedLid::Nothing
    } else {
        OpenedLid::ScreenOn
    }
}

struct Wishes {
    alone: ShutAlone,
    lid_awake: bool,
    claude_busy: bool,
}

fn wishes_read(hub: &Hub, core_dir: &Path, awake_dir: &Path) -> Wishes {
    Wishes {
        alone: idle::shut_alone(hub, core_dir),
        lid_awake: awake_dir.join(kept_awake::LID_AWAKE).exists(),
        claude_busy: awake_dir.join(kept_awake::CLAUDE_BUSY).exists(),
    }
}

fn awake_ended(awake_dir: &Path) {
    for name in [kept_awake::LID_AWAKE, kept_awake::SLEEP_DUE] {
        if let Err(error) = remove_if_present(&awake_dir.join(name)) {
            log::warn!("arrangement: {name}: {error}");
        }
    }
}

fn sleep_left_to_claude(awake_dir: &Path) {
    let made = fs::create_dir_all(awake_dir)
        .and_then(|()| fs::write(awake_dir.join(kept_awake::SLEEP_DUE), b""));
    if let Err(error) = made {
        log::warn!("arrangement: {}: {error}", kept_awake::SLEEP_DUE);
    }
}

async fn screen(code: &str) {
    if let Err(error) = socket::dispatch(code).await {
        log::warn!("arrangement: {code}: {error}");
    }
}

impl Arranging {
    pub(super) async fn lid_moved(&mut self) {
        time::sleep(ACPI_CATCHES_UP).await;
        let Some(connected) = self.read_screens().await else {
            return;
        };
        if self.lid == Lid::Open {
            self.lid_opened().await;
        }
        if self.arrived_with(connected).await == Arranged::AsBefore {
            self.lid_followed().await;
        }
        self.publish();
        if self.lid == Lid::Shut {
            self.lid_shut().await;
        }
    }

    async fn lid_followed(&mut self) {
        let layout = self.in_effect().clone();
        match self
            .applied(&layout, &layout, Lighting::UnderTheLidWillDo)
            .await
        {
            Ok(()) => {}
            Err(NotApplied::WouldGoDark) => {
                log::info!("arrangement: the lid would leave nothing lit; left as it is");
            }
            Err(NotApplied::Failed(text)) => {
                log::warn!("arrangement: following the lid: {text}");
                self.shown_after_a_failure(&layout, false).await;
            }
        }
    }

    async fn wishes(&self) -> Option<Wishes> {
        let hub = self.ctx.hub.clone();
        let core_dir = self.ctx.opts.dir.clone();
        let awake_dir = self.ctx.opts.shell_runtime_dir();
        match task::spawn_blocking(move || wishes_read(&hub, &core_dir, &awake_dir)).await {
            Ok(wishes) => Some(wishes),
            Err(error) => {
                log::warn!("arrangement: reading what the lid should do: {error}");
                None
            }
        }
    }

    async fn lid_opened(&self) {
        let Some(wishes) = self.wishes().await else {
            return;
        };
        match opened_lid_does(wishes.lid_awake, wishes.alone) {
            OpenedLid::AwakeEnds => {
                awake_ended(&self.ctx.opts.shell_runtime_dir());
                screen(SCREEN_ON).await;
            }
            OpenedLid::ScreenOn => screen(SCREEN_ON).await,
            OpenedLid::Nothing => {}
        }
    }

    pub(super) async fn lid_shut(&self) {
        if !self.acting() {
            return;
        }
        let Some(wishes) = self.wishes().await else {
            return;
        };
        let around = Around {
            others_lit: self.in_effect().lights_a_screen_besides_the_panel(),
            with_others: self.choices().lid,
            alone: wishes.alone,
            kept_awake: wishes.lid_awake && wishes.claude_busy,
        };
        match shut_lid_does(around) {
            ShutLid::OthersCarryOn => {}
            ShutLid::KeptAwake => {
                self.locked().await;
                screen(SCREEN_OFF).await;
                sleep_left_to_claude(&self.ctx.opts.shell_runtime_dir());
            }
            ShutLid::Sleep => self.slept(),
            ShutLid::LockAndDark => {
                self.locked().await;
                screen(SCREEN_OFF).await;
            }
            ShutLid::Dark => screen(SCREEN_OFF).await,
        }
    }

    fn reaches_the_session(&self) -> bool {
        if self.ctx.opts.profile == Profile::Live {
            return true;
        }
        log::info!("arrangement: a dev or test core leaves locking and sleeping to the live one");
        false
    }

    async fn locked(&self) {
        if !self.reaches_the_session() {
            return;
        }
        let status = AsyncCommand::new(LOGINCTL).arg(LOCK_SESSION).status().await;
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => log::warn!("arrangement: {LOGINCTL} {LOCK_SESSION}: {status}"),
            Err(error) => log::warn!("arrangement: {LOGINCTL} {LOCK_SESSION}: {error}"),
        }
    }

    fn slept(&self) {
        if !self.reaches_the_session() {
            return;
        }
        if let Err(error) = spawn_detached(Command::new(SLEEP_PROGRAM)) {
            log::warn!("arrangement: starting {SLEEP_PROGRAM}: {error}");
        }
    }
}
