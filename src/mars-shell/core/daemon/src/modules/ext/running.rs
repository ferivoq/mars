use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::{self, AbortHandle, JoinError, JoinSet};
use tokio::time::{self, Instant};

use crate::hooks::Hooks;
use crate::mailbox::{CAPACITY, Cmd, CmdError};
use crate::module::Ctx;
use crate::modules::theme::settings_file::SettingsError;

use super::link::{self, Link, STOPPED_AFTER_FAILURES};
use super::manifest::{self, Manifest};
use super::off_list::OffList;
use super::offers::{self, Offers};
use super::opening;
use super::row_status::{Reporter, RowStatuses};
use super::topic;
use super::{RESTART, STATUS_TOPIC, SWITCH, TOPIC};

const CLOSE_WITHIN: Duration = Duration::from_secs(2);
const STATUSES_APART: Duration = Duration::from_millis(250);

pub(super) struct Running {
    ctx: Ctx,
    hooks: Hooks,
    installed: Vec<Arc<Manifest>>,
    off: OffList,
    settings: PathBuf,
    links: JoinSet<()>,
    linked: BTreeMap<String, Linked>,
    statuses: watch::Sender<RowStatuses>,
    news: watch::Receiver<RowStatuses>,
    news_from: Instant,
}

struct Linked {
    sender: mpsc::Sender<Cmd>,
    task: AbortHandle,
}

pub(super) struct Removed {
    pub ids: Vec<String>,
    pub done: oneshot::Sender<()>,
}

impl Running {
    #[must_use]
    pub(super) fn new(
        ctx: Ctx,
        hooks: Hooks,
        installed: Vec<Arc<Manifest>>,
        settings: PathBuf,
    ) -> Running {
        let (statuses, news) = watch::channel(RowStatuses::default());
        Running {
            off: OffList::read(&settings),
            ctx,
            hooks,
            installed,
            settings,
            links: JoinSet::new(),
            linked: BTreeMap::new(),
            statuses,
            news,
            news_from: Instant::now(),
        }
    }

    pub(super) fn publish(&self) {
        self.ctx
            .state(TOPIC, topic::shown(&self.installed, &self.off));
    }

    pub(super) fn publish_statuses(&self) {
        let shown = self.statuses.borrow().shown();
        self.ctx.state(STATUS_TOPIC, shown);
    }

    pub(super) async fn serve(
        mut self,
        mut removals: mpsc::Receiver<Removed>,
    ) -> anyhow::Result<()> {
        let on: Vec<Arc<Manifest>> = self
            .installed
            .iter()
            .filter(|manifest| !self.off.is_off(&manifest.id))
            .cloned()
            .collect();
        for manifest in on {
            self.link(manifest, 0);
        }
        let offering = Offers::new(&self.ctx.hub, &self.installed, offers::record()).run();
        tokio::pin!(offering);
        loop {
            tokio::select! {
                cmd = self.ctx.cmd() => self.answer(cmd).await,
                Some(removed) = removals.recv() => self.unlink_removed(removed).await,
                Some(ended) = self.links.join_next(), if !self.links.is_empty() => log_link_end(ended),
                () = changed_since(&mut self.news, self.news_from) => {
                    self.publish_statuses();
                    self.news_from = Instant::now() + STATUSES_APART;
                }
                never = &mut offering => match never {},
            }
        }
    }

    fn link(&mut self, manifest: Arc<Manifest>, failures: usize) {
        let (sender, commands) = mpsc::channel(CAPACITY);
        let id = manifest.id.clone();
        let task = self.links.spawn(
            Link {
                ctx: self.ctx.clone(),
                hooks: self.hooks.clone(),
                socket: link::socket_path(&id),
                manifest,
                commands,
                reporter: Reporter::of(&id, &self.statuses),
                failures,
            }
            .run(),
        );
        self.linked.insert(id, Linked { sender, task });
    }

    async fn unlink(&mut self, id: &str) {
        let Some(Linked { sender, task }) = self.linked.remove(id) else {
            return;
        };
        drop(sender);
        if task.is_finished() {
            return;
        }
        if time::timeout(CLOSE_WITHIN, self.ended(task.id()))
            .await
            .is_err()
        {
            log::warn!("extension {id} didn't stop within {CLOSE_WITHIN:?}: its link is cut");
            task.abort();
            self.ended(task.id()).await;
        }
    }

    async fn stop(&mut self, id: &str) {
        self.unlink(id).await;
        Reporter::of(id, &self.statuses).forget();
        self.publish_statuses();
        if self.ctx.reaches_the_session() {
            link::stop_units(id).await;
        }
    }

    async fn ended(&mut self, task: task::Id) {
        while let Some(ended) = self.links.join_next_with_id().await {
            let ended_id = match &ended {
                Ok((ended_id, ())) => *ended_id,
                Err(error) => error.id(),
            };
            log_link_end(ended.map(drop));
            if ended_id == task {
                return;
            }
        }
    }

    async fn unlink_removed(&mut self, removed: Removed) {
        for id in &removed.ids {
            self.stop(id).await;
        }
        removed.done.send(()).ok();
    }

    async fn answer(&mut self, cmd: Cmd) {
        match cmd.verb.as_str() {
            SWITCH => {
                let switched = self.switch(&cmd.args).await;
                cmd.reply.send(switched);
            }
            RESTART => {
                let restarted = self.restart(&cmd.args).await;
                cmd.reply.send(restarted);
            }
            opening::OPEN => {
                let opened = self
                    .running_one(&cmd.args)
                    .and_then(|manifest| opening::open(&self.ctx.hub, &manifest));
                cmd.reply.send(opened);
            }
            offers::ANSWERED => offers::answered(&self.ctx.hub, cmd),
            _ => self.route(cmd),
        }
    }

    async fn switch(&mut self, args: &Value) -> Result<Value, CmdError> {
        let (id, on) = switch_args(args)?;
        let manifest = self.installed_as(id)?;
        if self.off.is_off(id) != on {
            return Ok(json!({ "on": on }));
        }
        let mut after = self.off.clone();
        after.set(id, on);
        after
            .write(&self.settings)
            .map_err(|error| not_written(&error))?;
        self.off = after;
        if on {
            self.link(manifest, 0);
        } else {
            self.stop(id).await;
        }
        self.publish();
        Ok(json!({ "on": on }))
    }

    async fn restart(&mut self, args: &Value) -> Result<Value, CmdError> {
        let manifest = self.running_one(args)?;
        self.stop(&manifest.id).await;
        if self.ctx.reaches_the_session() {
            link::forget_failed_starts(&manifest.id).await;
        }
        self.link(manifest, STOPPED_AFTER_FAILURES - 1);
        Ok(json!({}))
    }

    fn installed_as(&self, id: &str) -> Result<Arc<Manifest>, CmdError> {
        self.installed
            .iter()
            .find(|manifest| manifest.id == id)
            .cloned()
            .ok_or_else(|| CmdError::bad_request(format!("no extension {id} is installed")))
    }

    fn running_one(&self, args: &Value) -> Result<Arc<Manifest>, CmdError> {
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| CmdError::bad_request("id: an installed extension".into()))?;
        let manifest = self.installed_as(id)?;
        if self.off.is_off(id) {
            return Err(is_off(&manifest));
        }
        Ok(manifest)
    }

    fn route(&self, cmd: Cmd) {
        let Some((id, verb)) = cmd
            .verb
            .strip_prefix(manifest::EXTENSION_NAMESPACE)
            .and_then(|rest| rest.split_once('.'))
        else {
            let error = CmdError::unknown(format!("no command {}", cmd.verb));
            return cmd.reply.err(error);
        };
        let Some(manifest) = self.installed.iter().find(|manifest| manifest.id == id) else {
            let error = CmdError::unknown(format!("no extension {id} is installed"));
            return cmd.reply.err(error);
        };
        if !manifest.commands.contains(verb) {
            let error = CmdError::unknown(format!("{} has no command {verb}", manifest.name));
            return cmd.reply.err(error);
        }
        let Some(Linked { sender, .. }) = self.linked.get(id) else {
            return cmd.reply.err(is_off(manifest));
        };
        match sender.try_send(cmd) {
            Ok(()) => {}
            Err(TrySendError::Full(cmd)) => cmd.reply.err(CmdError::new(
                "busy",
                format!("{} has {CAPACITY} commands waiting", manifest.name),
            )),
            Err(TrySendError::Closed(cmd)) => cmd
                .reply
                .err(CmdError::unavailable(format!("{} stopped", manifest.name))),
        }
    }
}

fn switch_args(args: &Value) -> Result<(&str, bool), CmdError> {
    let id = args.get("id").and_then(Value::as_str);
    let on = args.get("on").and_then(Value::as_bool);
    let (Some(id), Some(on)) = (id, on) else {
        return Err(CmdError::bad_request(
            "id: an installed extension, and on: true or false".into(),
        ));
    };
    Ok((id, on))
}

fn is_off(manifest: &Manifest) -> CmdError {
    CmdError::unavailable(format!("{} is off", manifest.name))
}

fn not_written(error: &SettingsError) -> CmdError {
    CmdError::new("failed", error.to_string())
}

async fn changed_since(news: &mut watch::Receiver<RowStatuses>, from: Instant) {
    time::sleep_until(from).await;
    news.changed()
        .await
        .expect("the sender lives as long as the receiver, both in Running");
}

fn log_link_end(ended: Result<(), JoinError>) {
    if let Some(error) = ended.err().filter(JoinError::is_panic) {
        log::warn!("an extension's link panicked: {error}");
    }
}
