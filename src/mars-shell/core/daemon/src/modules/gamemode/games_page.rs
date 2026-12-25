use std::future;

use serde_json::Value;
use serde_json::json;
use tokio::sync::watch;
use tokio::task;
use tokio::task::JoinError;

use super::jobs::Jobs;
use super::launcher_script;
use super::library::Library;
use super::open_game::OpenGame;
use super::picture;
use crate::hub::Follower;
use crate::module::Ctx;
use crate::modules::theme::settings_file::GameModeSetting;
use crate::util::installed_package;
use crate::util::steam::installed;
use crate::util::system_root;

pub(super) const TOPIC: &str = "gamemode.games";
const SCREENS: &str = "hypr.monitors";
const LOWEST_LIMIT: u32 = 30;
const PARTS_OF_THE_SCREENS_RATE: [f64; 3] = [4.0, 2.0, 1.0];
const REPO_OF_32_BIT: &str = "sync/multilib.db";
const STORE: &str = "store";
const OVERLAY_ALONE: &str = "pkg:mangohud";
const OVERLAY_WITH_32_BIT: &str = "mangohud";

pub(super) enum Change {
    Followed,
    Screens,
}

struct Shown {
    screens: Follower,
    read: Read,
}

struct Read {
    library: Library,
    has_32_bit_packages: bool,
}

pub(super) struct GamesPage {
    followed: watch::Receiver<bool>,
    machine: Option<Value>,
    shown: Option<Shown>,
}

fn read() -> Read {
    let sysroot = system_root();
    let library = Library::read(&installed::root(), &sysroot);
    let has_32_bit_packages = installed_package::pacman_database(&sysroot)
        .join(REPO_OF_32_BIT)
        .exists();
    Read {
        library,
        has_32_bit_packages,
    }
}

fn overlay_app(has_32_bit_packages: bool, store: Option<&Value>) -> &'static str {
    let store_knows_its_apps =
        store.is_some_and(|store| store["catalog"]["ready"] == Value::Bool(true));
    if has_32_bit_packages && store_knows_its_apps {
        OVERLAY_WITH_32_BIT
    } else {
        OVERLAY_ALONE
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a screen's rate is a few hundred, and the fold starts at 0"
)]
fn frame_limits(screens: Option<&Value>) -> Vec<u32> {
    let fastest = screens
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|screen| screen.get("refresh")?.as_f64())
        .fold(0.0, f64::max);
    let mut limits: Vec<u32> = PARTS_OF_THE_SCREENS_RATE
        .into_iter()
        .map(|part| (fastest / part).round() as u32)
        .filter(|limit| *limit >= LOWEST_LIMIT)
        .collect();
    if limits.is_empty() {
        limits.push(LOWEST_LIMIT);
    }
    limits
}

impl GamesPage {
    #[must_use]
    pub(super) fn of(ctx: &Ctx) -> GamesPage {
        GamesPage {
            followed: ctx
                .hub
                .subscribed(TOPIC)
                .expect("the module declares its topic before it runs"),
            machine: None,
            shown: None,
        }
    }

    pub(super) async fn changed(&mut self) -> Result<Change, watch::error::RecvError> {
        let screens = async {
            match self.shown.as_mut() {
                Some(shown) => shown.screens.changed_topics().await,
                None => future::pending().await,
            }
        };
        tokio::select! {
            followed = self.followed.changed() => followed.map(|()| Change::Followed),
            _ = screens => Ok(Change::Screens),
        }
    }

    pub(super) async fn follow(&mut self, ctx: &Ctx) -> Result<(), JoinError> {
        if !*self.followed.borrow_and_update() {
            self.shown = None;
            ctx.state(TOPIC, json!({}));
            return Ok(());
        }
        let screens = ctx.hub.follow(&[SCREENS]);
        let (read, machine) = tokio::join!(task::spawn_blocking(read), async {
            match self.machine.take() {
                Some(known) => Some(known),
                None => launcher_script::machine().await,
            }
        });
        self.machine = machine;
        self.shown = Some(Shown {
            screens,
            read: read?,
        });
        Ok(())
    }

    pub(super) async fn read_again(&mut self) -> Result<(), JoinError> {
        if let Some(shown) = self.shown.as_mut() {
            shown.read = task::spawn_blocking(read).await?;
        }
        Ok(())
    }

    pub(super) fn publish(
        &self,
        ctx: &Ctx,
        settings: &GameModeSetting,
        open: Option<&OpenGame>,
        jobs: &Jobs,
    ) {
        let Some(Shown { read, .. }) = &self.shown else {
            return;
        };
        let of_machine = |key: &str| self.machine.as_ref().and_then(|machine| machine.get(key));
        ctx.state(
            TOPIC,
            json!({
                "every": picture::json_of(settings.every_game),
                "frame_limits": frame_limits(ctx.hub.get(SCREENS).as_ref()),
                "chips": of_machine("chips").unwrap_or(&json!([])),
                "latest_dlss": of_machine("latest_dlss").unwrap_or(&Value::Bool(false)),
                "overlay_app": overlay_app(
                    read.has_32_bit_packages,
                    ctx.hub.get(STORE).as_ref(),
                ),
                "steam_ready": read.library.steam_has_run(),
                "tools": read.library.tools(),
                "default_tool": read.library.default_tool(),
                "games": read.library.games(settings),
                "changing": jobs.changing(),
                "playing": playing(settings, open, jobs),
            }),
        );
    }
}

fn playing(settings: &GameModeSetting, open: Option<&OpenGame>, jobs: &Jobs) -> Option<Value> {
    if let Some(restarting) = jobs.restarting() {
        let mut state = restarting.clone();
        state["restarting"] = Value::Bool(true);
        return Some(state);
    }
    let open = open?;
    let chosen = settings.picture_of(&open.launch.app_id);
    let mut state = open.state();
    state["restarting"] = Value::Bool(false);
    state["window"] = Value::Bool(open.window.is_some());
    state["live"] = Value::Bool(open.is_live());
    state["waits"] = json!(
        open.started_with
            .map(|started| started.waits_for_a_restart(chosen))
            .unwrap_or_default()
    );
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_brings_its_32_bit_half_once_the_store_can_tell() {
        let ready = json!({"catalog": {"ready": true}});
        let loading = json!({"catalog": {"ready": false}});
        for (has_32_bit_packages, store, app) in [
            (true, Some(&ready), OVERLAY_WITH_32_BIT),
            (true, Some(&loading), OVERLAY_ALONE),
            (true, None, OVERLAY_ALONE),
            (false, Some(&ready), OVERLAY_ALONE),
        ] {
            assert_eq!(overlay_app(has_32_bit_packages, store), app);
        }
    }

    #[test]
    fn the_limits_are_whole_parts_of_the_fastest_screens_rate() {
        for (rates, limits) in [
            (vec![120.0], vec![30, 60, 120]),
            (vec![59.94], vec![30, 60]),
            (vec![60.0, 143.998], vec![36, 72, 144]),
            (vec![165.0], vec![41, 83, 165]),
            (vec![50.0], vec![50]),
            (vec![], vec![30]),
        ] {
            let screens: Value = rates.iter().map(|rate| json!({"refresh": rate})).collect();
            assert_eq!(frame_limits(Some(&screens)), limits, "{rates:?}");
        }
    }
}
