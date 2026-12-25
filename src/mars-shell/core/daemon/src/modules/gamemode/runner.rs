use std::future;

use serde_json::Value;
use serde_json::json;
use tokio::task;
use tokio::task::JoinError;

use super::choices;
use super::games_page::Change;
use super::games_page::GamesPage;
use super::ge_offer;
use super::ge_offer::GeOffer;
use super::jobs::Finished;
use super::jobs::Jobs;
use super::launcher_script;
use super::open_game::OpenGame;
use super::picture;
use super::playing;
use super::playing::Edit;
use super::playing::Playing;
use super::processes;
use super::processes::Launch;
use super::steam_change;
use super::steam_change::SteamChange;
use super::transactions::Transactions;
use crate::hub::Follower;
use crate::mailbox::Cmd;
use crate::mailbox::CmdError;
use crate::mailbox::Reply;
use crate::module::Ctx;
use crate::modules::theme::settings_file::Entry;
use crate::modules::theme::settings_file::GAME_MODE;
use crate::modules::theme::settings_file::GAME_MODE_GAMES;
use crate::modules::theme::settings_file::GamePicture;
use crate::util::steam::installed;

pub(super) const TOPIC: &str = "gamemode";

struct Answer {
    reply: Reply,
    result: Result<Value, CmdError>,
}

struct Runner {
    ctx: Ctx,
    playing: Playing,
    open: Option<OpenGame>,
    jobs: Jobs,
    page: GamesPage,
    ge_offer: GeOffer,
}

async fn ended(open: Option<&OpenGame>) {
    match open {
        Some(open) => open.ended().await,
        None => future::pending().await,
    }
}

async fn every_launch() -> Result<Vec<Launch>, JoinError> {
    task::spawn_blocking(|| processes::launches(&processes::proc_folder())).await
}

fn edit_of(args: &Value) -> Result<Edit, CmdError> {
    let game = steam_change::game_in(args)?;
    let mut entries = picture::entries(args)?;
    if game.is_none() {
        entries.extend(choices::entries(args)?);
    }
    if entries.is_empty() {
        return Err(CmdError::bad_request("nothing to set".into()));
    }
    Ok(Edit {
        table: game.map_or_else(
            || GAME_MODE.to_string(),
            |app_id| format!("{GAME_MODE_GAMES}.{app_id}"),
        ),
        entries: entries
            .into_iter()
            .map(|(key, entry)| (key.to_string(), entry))
            .collect(),
    })
}

pub(super) async fn run(ctx: Ctx) -> anyhow::Result<()> {
    let active_window = ctx.hub.follow(&[playing::ACTIVE_WINDOW]);
    let transactions = Transactions::watched();
    let runner = Runner::start(ctx).await?;
    runner.run(active_window, transactions).await
}

impl Runner {
    async fn start(ctx: Ctx) -> Result<Runner, JoinError> {
        let mut runner = Runner {
            playing: Playing::start(&ctx).await?,
            page: GamesPage::of(&ctx),
            open: None,
            jobs: Jobs::default(),
            ge_offer: GeOffer::default(),
            ctx,
        };
        runner.find_open_game().await?;
        runner.page.follow(&runner.ctx).await?;
        runner.publish().await;
        runner.publish_page();
        let installed = runner.playing.installed();
        runner.ge_offer.consider(&runner.ctx, installed).await?;
        Ok(runner)
    }

    async fn run(
        mut self,
        mut active_window: Follower,
        mut transactions: Transactions,
    ) -> anyhow::Result<()> {
        loop {
            let mut answer = None;
            let mut changes_page = true;
            tokio::select! {
                _ = active_window.changed_topics() => {
                    self.playing.follow_focus(&self.ctx).await?;
                    changes_page = self.open_focused_game().await?;
                }
                ended = transactions.ended() => {
                    ended?;
                    self.playing.packages_changed().await?;
                    self.page.read_again().await?;
                    self.ge_offer.consider(&self.ctx, self.playing.installed()).await?;
                }
                () = self.ge_offer.ask_again() => {
                    self.ge_offer.consider(&self.ctx, self.playing.installed()).await?;
                }
                () = ended(self.open.as_ref()) => {
                    self.open = None;
                    self.find_open_game().await?;
                    self.page.read_again().await?;
                }
                changed = self.page.changed() => match changed? {
                    Change::Followed => {
                        self.page.follow(&self.ctx).await?;
                        self.find_open_game().await?;
                    }
                    Change::Screens => {}
                },
                Some(job) = self.jobs.ended() => answer = Some(self.job_ended(job?).await?),
                cmd = self.ctx.cmd() => answer = self.command(cmd).await,
            }
            self.publish().await;
            if changes_page {
                self.publish_page();
            }
            if let Some(Answer { reply, result }) = answer {
                reply.send(result);
            }
        }
    }

    async fn open_focused_game(&mut self) -> Result<bool, JoinError> {
        let Some(launch) = self.playing.focused_launch().cloned() else {
            return Ok(false);
        };
        let focused = self.playing.focused().clone();
        let is_another = self.open.as_ref().is_none_or(|open| open.launch != launch);
        if is_another {
            self.open = OpenGame::of(launch, Some(&focused.title)).await?;
        }
        let Some(open) = &mut self.open else {
            return Ok(is_another);
        };
        if open.window == focused.window {
            return Ok(is_another);
        }
        let was_known = !is_another && open.started_with.is_some();
        open.shown_in(focused.window).await?;
        if !was_known {
            self.catch_up().await;
        }
        Ok(true)
    }

    async fn find_open_game(&mut self) -> Result<(), JoinError> {
        self.open_focused_game().await?;
        if self.open.is_some() {
            return Ok(());
        }
        for launch in every_launch().await? {
            self.open = OpenGame::of(launch, None).await?;
            if self.open.is_some() {
                self.catch_up().await;
                break;
            }
        }
        Ok(())
    }

    fn picture_of_open_game(&self) -> Option<GamePicture> {
        let open = self.open.as_ref()?;
        Some(self.playing.settings().picture_of(&open.launch.app_id))
    }

    async fn catch_up(&self) {
        let started_with = self.open.as_ref().and_then(|open| open.started_with);
        if started_with.map(|started| started.picture) != self.picture_of_open_game() {
            self.refresh_open_game().await;
        }
    }

    async fn refresh_open_game(&self) {
        if let Some(open) = self.open.as_ref().filter(|open| open.is_live()) {
            launcher_script::refresh(&open.launch.app_id).await;
        }
    }

    async fn publish(&mut self) {
        self.playing.keep_awake(&self.ctx).await;
        self.ctx
            .state(TOPIC, self.playing.state(self.open.as_ref()));
    }

    fn publish_page(&self) {
        self.page.publish(
            &self.ctx,
            self.playing.settings(),
            self.open.as_ref(),
            &self.jobs,
        );
    }

    async fn job_ended(&mut self, job: Finished) -> Result<Answer, JoinError> {
        let mut result = job.answer;
        if let (Ok(()), Some(edit)) = (&result, job.then) {
            result = self.save(edit).await;
        }
        self.find_open_game().await?;
        self.page.read_again().await?;
        Ok(Answer {
            reply: job.reply,
            result: result.map(|()| json!({})),
        })
    }

    async fn command(&mut self, cmd: Cmd) -> Option<Answer> {
        let result = match cmd.verb.as_str() {
            "gamemode.set" => self.set(&cmd.args).await,
            "gamemode.reset" => self.reset(&cmd.args).await,
            "gamemode.back_to_game" => self.back_to_game().await,
            "gamemode.change_steam" => match self.steam_change(&cmd.args) {
                Ok((change, then)) => {
                    self.jobs
                        .change_steam(installed::root(), change, then, cmd.reply);
                    return None;
                }
                Err(error) => Err(error),
            },
            "gamemode.restart_game" => match self.game_to_restart(&cmd.args) {
                Ok(game) => {
                    let (launch, state) = (game.launch.clone(), game.state());
                    self.jobs.restart(launch, state, cmd.reply);
                    return None;
                }
                Err(error) => Err(error),
            },
            ge_offer::ANSWERED => {
                ge_offer::answer(&self.ctx, cmd);
                return None;
            }
            verb => Err(CmdError::unknown(format!("no command {verb}"))),
        };
        Some(Answer {
            reply: cmd.reply,
            result: result.map(|()| json!({})),
        })
    }

    async fn save(&mut self, edit: Edit) -> Result<(), CmdError> {
        let before = self.picture_of_open_game();
        self.playing.save(edit).await?;
        if self.picture_of_open_game() != before {
            self.refresh_open_game().await;
        }
        Ok(())
    }

    async fn set(&mut self, args: &Value) -> Result<(), CmdError> {
        self.ctx.acting()?;
        self.save(edit_of(args)?).await
    }

    async fn reset(&mut self, args: &Value) -> Result<(), CmdError> {
        self.ctx.acting()?;
        let app_id = steam_change::game_in(args)?
            .ok_or_else(|| CmdError::bad_request("game: a game's id".into()))?;
        self.save(Edit {
            table: GAME_MODE_GAMES.to_string(),
            entries: vec![(app_id, Entry::Absent)],
        })
        .await
    }

    async fn back_to_game(&self) -> Result<(), CmdError> {
        let address = self
            .open
            .as_ref()
            .and_then(|open| open.window.as_ref())
            .ok_or_else(|| CmdError::not_found("The game has no window yet".into()))?;
        let focused = self
            .ctx
            .hub
            .ask("hypr.focus_window", json!({"address": address}));
        focused
            .await
            .map_err(|_| CmdError::unavailable("hypr is gone".into()))?
            .map(|_| ())
    }

    fn steam_change(&self, args: &Value) -> Result<(SteamChange, Option<Edit>), CmdError> {
        self.ctx.acting()?;
        let change = SteamChange::asked(args)?;
        let then = args.get("then").map(edit_of).transpose()?;
        if !self.playing.installed().steam {
            return Err(CmdError::unavailable("Steam isn't installed".into()));
        }
        self.jobs.idle()?;
        Ok((change, then))
    }

    fn game_to_restart(&self, args: &Value) -> Result<&OpenGame, CmdError> {
        self.ctx.acting()?;
        self.jobs.idle()?;
        let asked = args
            .get("pid")
            .and_then(Value::as_u64)
            .ok_or_else(|| CmdError::bad_request("pid: the open game's".into()))?;
        self.open
            .as_ref()
            .filter(|open| u64::from(open.launch.pid) == asked)
            .ok_or_else(|| CmdError::not_found("That game isn't open any more".into()))
    }
}
