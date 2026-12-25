use std::time::Duration;

use serde_json::json;
use tokio::sync::mpsc::{self, Receiver};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::Instant;

use super::commands::Change;
use super::known::Known;
use super::last_used::{self, LastUsed};
use super::options_file::OptionsFile;
use super::scan::{self, News};
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::module::Ctx;
use crate::util::sleep_until;

pub(super) const TOPIC: &str = "printers";
const AGAIN_WHILE_PRINTING: Duration = Duration::from_secs(3);
const AGAIN: Duration = Duration::from_secs(15);
const STILL_ARRIVING: Duration = Duration::from_secs(3);
const NEWS_WAITING: usize = 16;

struct Scan {
    news: Receiver<News>,
    task: JoinHandle<()>,
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub(super) struct Following {
    known: Known,
    followed: bool,
    scan: Option<Scan>,
    scanned_before: bool,
    scan_due: Option<Instant>,
    options: OptionsFile,
    changes: JoinSet<(Reply, Result<(), CmdError>)>,
}

impl Following {
    pub(super) async fn run(mut self, ctx: &Ctx) -> anyhow::Result<()> {
        let mut followed = ctx
            .hub
            .subscribed(TOPIC)
            .expect("the module declares its topic before it runs");
        let mut last_used = LastUsed::watch(ctx).await;
        self.publish(ctx);
        self.follow(*followed.borrow_and_update());
        loop {
            tokio::select! {
                changed = followed.changed() => {
                    changed?;
                    self.follow(*followed.borrow_and_update());
                    if self.followed {
                        last_used.keep_subscribed(ctx);
                    }
                }
                () = sleep_until(self.scan_due), if self.scan.is_none() => self.start_scan(ctx),
                news = next_of(self.scan.as_mut()) => self.hear(ctx, news),
                Some(done) = self.changes.join_next() => self.settled(done),
                Some(()) = last_used.printed() => {
                    last_used::make_default(ctx, self.options.clone());
                    self.scan_anew();
                }
                cmd = ctx.cmd() => self.answer(ctx, cmd),
            }
        }
    }

    fn follow(&mut self, followed: bool) {
        self.followed = followed;
        self.scan_due = followed.then(Instant::now);
        if !followed {
            self.scan = None;
            self.scanned_before = false;
        }
    }

    fn start_scan(&mut self, ctx: &Ctx) {
        let (sender, news) = mpsc::channel(NEWS_WAITING);
        let task = ctx.spawn(scan::scan(self.known.printers(), sender));
        self.scan = Some(Scan { news, task });
        self.scan_due = None;
    }

    fn hear(&mut self, ctx: &Ctx, news: Option<News>) {
        match news {
            Some(News::Listed(printers, jobs)) => self.known.listed(printers, jobs),
            Some(News::Unavailable(error)) => self.known.cannot_list(error.msg),
            Some(News::Read(printer)) => self.known.found(*printer),
            None => {
                self.scan = None;
                let wait = if !self.scanned_before {
                    STILL_ARRIVING
                } else if self.known.printing() {
                    AGAIN_WHILE_PRINTING
                } else {
                    AGAIN
                };
                self.scanned_before = true;
                self.scan_due = self.followed.then(|| Instant::now() + wait);
                return;
            }
        }
        self.publish(ctx);
    }

    fn publish(&self, ctx: &Ctx) {
        ctx.state(TOPIC, self.known.told());
    }

    fn answer(&mut self, ctx: &Ctx, cmd: Cmd) {
        let change = ctx
            .acting()
            .and_then(|()| Change::of(&cmd.verb, &cmd.args, &self.known));
        match change {
            Ok(change) => {
                let reply = cmd.reply;
                let options = self.options.clone();
                self.changes
                    .spawn(async move { (reply, change.make(&options).await) });
            }
            Err(error) => cmd.reply.err(error),
        }
    }

    fn settled(&mut self, done: Result<(Reply, Result<(), CmdError>), tokio::task::JoinError>) {
        match done {
            Ok((reply, outcome)) => reply.send(outcome.map(|()| json!({}))),
            Err(error) => log::warn!("printers: a change stopped: {error}"),
        }
        self.scan_anew();
    }

    fn scan_anew(&mut self) {
        self.scan = None;
        self.scan_due = self.followed.then(Instant::now);
    }
}

async fn next_of(scan: Option<&mut Scan>) -> Option<News> {
    match scan {
        Some(scan) => scan.news.recv().await,
        None => std::future::pending().await,
    }
}
