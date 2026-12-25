use std::collections::VecDeque;
use std::future;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::task::{self, JoinError, JoinSet};
use tokio::time::Instant;

use super::config_watch::{ConfigWatch, LINKS, config_changed};
use super::joining::{self, Answer, Joining};
use super::listening::{self, Listener};
use super::page;
use super::root_half::{self, FirewallState, RootHalf, Step};
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::module::Ctx;
use crate::util::sleep_until;

pub(super) const TOPIC: &str = "firewall";
const QUIET: Duration = Duration::from_millis(150);
const PROGRAMS_LOOKED_AT_EVERY: Duration = Duration::from_secs(2);
const PROC: &str = "proc";
const INTERNAL: &str = "internal";

enum Known {
    Unread,
    Read(FirewallState),
    Unavailable(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Page,
    NewNetwork,
}

struct Seen {
    state: Result<FirewallState, CmdError>,
    listeners: Vec<Listener>,
    purpose: Purpose,
}

struct Changed {
    reply: Reply,
    outcome: Result<(), CmdError>,
    after: Result<FirewallState, CmdError>,
}

struct Wanted {
    steps: Vec<Step>,
    reply: Reply,
}

pub(super) struct Following {
    root: Arc<RootHalf>,
    known: Known,
    listeners: Vec<Listener>,
    config_watch: Option<ConfigWatch>,
    read_due: Option<Instant>,
    programs_due: Option<Instant>,
    reading: JoinSet<Seen>,
    looking: JoinSet<Vec<Listener>>,
    changes: JoinSet<Changed>,
    changing: Vec<String>,
    wanted: VecDeque<Wanted>,
    joining: Option<Joining>,
}

impl Following {
    #[must_use]
    pub(super) fn new(root: RootHalf, ctx: &Ctx) -> Following {
        let joining = ctx
            .acting()
            .is_ok()
            .then(|| Joining::watching(&root.path(LINKS)));
        Following {
            root: Arc::new(root),
            known: Known::Unread,
            listeners: Vec::new(),
            config_watch: None,
            read_due: None,
            programs_due: None,
            reading: JoinSet::new(),
            looking: JoinSet::new(),
            changes: JoinSet::new(),
            changing: Vec::new(),
            wanted: VecDeque::new(),
            joining,
        }
    }

    pub(super) async fn run(mut self, ctx: &Ctx) -> anyhow::Result<()> {
        let mut followed = ctx
            .hub
            .subscribed(TOPIC)
            .expect("the module declares its topic before it runs");
        self.publish(ctx);
        self.follow(*followed.borrow_and_update());
        loop {
            let join_due = self.joining.as_ref().and_then(Joining::due);
            tokio::select! {
                changed = followed.changed() => {
                    changed?;
                    self.follow(*followed.borrow_and_update());
                }
                changed = config_changed(self.config_watch.as_ref()) => {
                    self.note_config_change(changed);
                }
                changed = links_changed(self.joining.as_ref()) => {
                    if let Some(joining) = &mut self.joining {
                        joining.note_change(changed);
                    }
                }
                () = sleep_until(self.read_due), if self.idle() => {
                    self.read_due = None;
                    self.read(Purpose::Page);
                }
                () = sleep_until(join_due), if self.idle() => self.read(Purpose::NewNetwork),
                () = sleep_until(self.programs_due), if self.looking.is_empty() => {
                    self.programs_due = Some(Instant::now() + PROGRAMS_LOOKED_AT_EVERY);
                    let root = Arc::clone(&self.root);
                    let known = self.listeners.clone();
                    self.looking.spawn_blocking(move || look(&root, &known));
                }
                Some(looked) = self.looking.join_next() => self.note_programs(ctx, looked),
                Some(read) = self.reading.join_next() => self.note_read(ctx, read),
                Some(done) = self.changes.join_next() => self.settled(ctx, done),
                cmd = ctx.cmd() => self.answer(ctx, cmd),
            }
        }
    }

    fn idle(&self) -> bool {
        self.reading.is_empty() && self.changes.is_empty()
    }

    fn follow(&mut self, followed: bool) {
        self.config_watch = followed.then(|| ConfigWatch::of(&self.root)).flatten();
        self.read_due = followed.then(Instant::now);
        self.programs_due = followed.then(|| Instant::now() + PROGRAMS_LOOKED_AT_EVERY);
    }

    fn read(&mut self, purpose: Purpose) {
        let root = Arc::clone(&self.root);
        let known = self.listeners.clone();
        self.reading.spawn_blocking(move || Seen {
            state: root.state(),
            listeners: look(&root, &known),
            purpose,
        });
    }

    fn note_config_change(&mut self, changed: io::Result<bool>) {
        let concerns_firewall = changed.unwrap_or_else(|error| {
            log::warn!("firewall: following its settings: {error}");
            self.config_watch = None;
            true
        });
        if concerns_firewall && self.changes.is_empty() {
            self.read_due.get_or_insert_with(|| Instant::now() + QUIET);
        }
    }

    fn note_programs(&mut self, ctx: &Ctx, looked: Result<Vec<Listener>, JoinError>) {
        match looked {
            Ok(listeners) => {
                self.listeners = listeners;
                self.publish(ctx);
            }
            Err(error) => log::warn!("firewall: looking at what is running: {error}"),
        }
    }

    fn note_read(&mut self, ctx: &Ctx, read: Result<Seen, JoinError>) {
        let seen = match read {
            Ok(seen) => seen,
            Err(error) => {
                self.know(ctx, Err(internal(&error)));
                return;
            }
        };
        if let (Purpose::NewNetwork, Some(joining)) = (seen.purpose, &mut self.joining) {
            joining.looked();
        }
        self.listeners = seen.listeners;
        self.know(ctx, seen.state);
        if let (Purpose::NewNetwork, Some(joining), Known::Read(state)) =
            (seen.purpose, &mut self.joining, &self.known)
        {
            joining.ask_if_new(&ctx.hub, state, &self.listeners);
        }
    }

    fn know(&mut self, ctx: &Ctx, read: Result<FirewallState, CmdError>) {
        self.known = match read {
            Ok(state) => Known::Read(state),
            Err(error) => Known::Unavailable(error.msg),
        };
        if let (Some(joining), Known::Read(state)) = (&mut self.joining, &self.known) {
            joining.withdraw_if_settled(&ctx.hub, state);
        }
        self.publish(ctx);
    }

    fn publish(&self, ctx: &Ctx) {
        let unread = FirewallState::default();
        let (read, state, unavailable) = match &self.known {
            Known::Unread => (false, &unread, None),
            Known::Read(state) => (true, state, None),
            Known::Unavailable(why) => (true, &unread, Some(why.as_str())),
        };
        let mut fields = page::fields(state, &self.listeners);
        fields["read"] = read.into();
        fields["unavailable"] = unavailable.into();
        fields["changing"] = self.changing_or_waiting().into();
        ctx.state(TOPIC, fields);
    }

    fn changing_or_waiting(&self) -> Vec<String> {
        let waiting = self
            .wanted
            .iter()
            .flat_map(|wanted| &wanted.steps)
            .map(|step| step.changes.clone());
        self.changing.iter().cloned().chain(waiting).collect()
    }

    fn answer(&mut self, ctx: &Ctx, cmd: Cmd) {
        let steps = match steps_wanted(ctx, &cmd) {
            Ok(steps) => steps,
            Err(error) => return cmd.reply.err(error),
        };
        if steps.is_empty() {
            return cmd.reply.ok(json!({}));
        }
        self.wanted.push_back(Wanted {
            steps,
            reply: cmd.reply,
        });
        self.begin_next();
        self.publish(ctx);
    }

    fn begin_next(&mut self) {
        if !self.changes.is_empty() {
            return;
        }
        let Some(Wanted { steps, reply }) = self.wanted.pop_front() else {
            return;
        };
        self.changing = steps.iter().map(|step| step.changes.clone()).collect();
        self.read_due = None;
        self.reading = JoinSet::new();
        let root = Arc::clone(&self.root);
        self.changes.spawn(change_and_read(root, steps, reply));
    }

    fn settled(&mut self, ctx: &Ctx, done: Result<Changed, JoinError>) {
        self.changing.clear();
        self.begin_next();
        let changed = match done {
            Ok(changed) => changed,
            Err(error) => {
                log::warn!("firewall: changing stopped: {error}");
                self.read_due = Some(Instant::now());
                self.publish(ctx);
                return;
            }
        };
        self.know(ctx, changed.after);
        changed.reply.send(changed.outcome.map(|()| json!({})));
    }
}

async fn change_and_read(root: Arc<RootHalf>, steps: Vec<Step>, reply: Reply) -> Changed {
    let done = task::spawn_blocking(move || (root.change(&steps), root.state())).await;
    let (outcome, after) =
        done.unwrap_or_else(|error| (Err(internal(&error)), Err(internal(&error))));
    Changed {
        reply,
        outcome,
        after,
    }
}

fn look(root: &RootHalf, known: &[Listener]) -> Vec<Listener> {
    let person = rustix::process::getuid().as_raw();
    listening::listeners(&root.path(PROC), person, known)
}

async fn links_changed(joining: Option<&Joining>) -> io::Result<()> {
    match joining {
        Some(joining) => joining.changed().await,
        None => future::pending().await,
    }
}

fn internal(error: &JoinError) -> CmdError {
    CmdError::new(INTERNAL, error.to_string())
}

fn steps_wanted(ctx: &Ctx, cmd: &Cmd) -> Result<Vec<Step>, CmdError> {
    if cmd.verb != joining::ANSWERED {
        ctx.acting()?;
        return root_half::steps(&cmd.verb, &cmd.args);
    }
    match joining::answer(&cmd.args)? {
        Answer::OpenPage => {
            joining::open_page(&ctx.hub);
            Ok(Vec::new())
        }
        Answer::Change(steps) => {
            ctx.acting()?;
            Ok(steps)
        }
    }
}
