use std::time::Duration;

use tokio::time::Instant;

use crate::frame::SEQUENCES;
use crate::request::Change;
use crate::request::Command;
use crate::request::Generation;
use crate::request::Query;
use crate::request::Request;

pub(super) const ACK_WITHIN: Duration = Duration::from_millis(1250);
pub(super) const RESENDS_AT_MOST: u8 = 2;

#[derive(Clone, Copy, Debug)]
struct Awaiting {
    command: Command,
    until: Instant,
    resends: u8,
    resend_due: bool,
}

#[derive(Debug, Default)]
pub(super) struct Wire {
    seq: u8,
    awaiting: Option<Awaiting>,
    acks_owed: Vec<u8>,
    asked: Vec<Query>,
    to_read_back: Vec<Query>,
    held: Vec<Change>,
    unread: Vec<Change>,
    gave_up: bool,
}

impl Wire {
    #[must_use]
    pub(super) fn seq(&self) -> u8 {
        self.seq
    }

    #[must_use]
    pub(super) fn takes_a_command(&self) -> bool {
        self.awaiting.is_none() && !self.gave_up
    }

    #[must_use]
    pub(super) fn gave_up(&self) -> bool {
        self.gave_up
    }

    #[must_use]
    pub(super) fn takes_a_set(&self) -> bool {
        self.takes_a_command() && self.held.is_empty()
    }

    pub(super) fn hold(&mut self, change: Change) {
        keep_latest(&mut self.held, change);
    }

    #[must_use]
    pub(super) fn latest_set(&self, query: Query) -> Option<Change> {
        let same = |change: &Change| change.read_back() == query;
        let held = self.held.iter().copied().find(same);
        held.or_else(|| self.unread.iter().copied().find(same))
    }

    pub(super) fn heard_data(&mut self, seq: u8) {
        self.acks_owed.push(other_seq(seq));
    }

    pub(super) fn acknowledged(&mut self, seq: u8) {
        let awaiting = self.awaiting.filter(|_| seq == other_seq(self.seq));
        if let Some(awaiting) = awaiting {
            self.seq = seq;
            self.awaiting = None;
            self.done_with(awaiting.command);
        }
    }

    fn done_with(&mut self, command: Command) {
        if let Command::Ask(query) = command {
            self.unread.retain(|change| change.read_back() != query);
        }
    }

    #[must_use]
    pub(super) fn requests(&self, generation: Generation, wanted: &[Query]) -> Vec<Request> {
        if self.gave_up {
            return Vec::new();
        }
        let acks = self.acks_owed.iter().copied();
        let mut requests: Vec<Request> = acks.map(|seq| Request::Acknowledge { seq }).collect();
        let command = match self.awaiting {
            Some(awaiting) => awaiting.resend_due.then_some(awaiting.command),
            None => self.next_command(wanted),
        };
        requests.extend(command.map(|command| Request::Command {
            seq: self.seq,
            generation,
            command,
        }));
        requests
    }

    fn next_command(&self, wanted: &[Query]) -> Option<Command> {
        let held = self.held.first().copied().map(Command::Set);
        held.or_else(|| self.next_question(wanted).map(Command::Ask))
    }

    fn next_question(&self, wanted: &[Query]) -> Option<Query> {
        let not_asked = wanted.iter().find(|query| !self.asked.contains(query));
        self.to_read_back.first().or(not_asked).copied()
    }

    #[must_use]
    pub(super) fn wake_at(&self) -> Option<Instant> {
        let awaiting = self.awaiting.filter(|_| !self.gave_up);
        awaiting.map(|awaiting| awaiting.until)
    }

    pub(super) fn woke(&mut self, now: Instant) -> Option<Command> {
        let awaiting = self.awaiting.filter(|awaiting| awaiting.until <= now)?;
        let again = awaiting.resends < RESENDS_AT_MOST;
        self.awaiting = again.then(|| Awaiting {
            until: now + ACK_WITHIN,
            resends: awaiting.resends + 1,
            resend_due: true,
            ..awaiting
        });
        if again {
            return None;
        }
        self.done_with(awaiting.command);
        Some(awaiting.command)
    }

    pub(super) fn sent(&mut self, request: Request, now: Instant) {
        match request {
            Request::Acknowledge { seq } => {
                let owed = self.acks_owed.iter().position(|owed| *owed == seq);
                if let Some(at) = owed {
                    self.acks_owed.remove(at);
                }
            }
            Request::Command { command, .. } => self.sent_command(command, now),
        }
    }

    fn sent_command(&mut self, command: Command, now: Instant) {
        let awaited = self.awaiting.as_mut();
        let resent = awaited.filter(|awaiting| awaiting.resend_due && awaiting.command == command);
        if let Some(awaiting) = resent {
            awaiting.resend_due = false;
            return;
        }
        self.awaiting = Some(Awaiting {
            command,
            until: now + ACK_WITHIN,
            resends: 0,
            resend_due: false,
        });
        self.note(command);
    }

    fn note(&mut self, command: Command) {
        match command {
            Command::Ask(query) => {
                let read_back = self.to_read_back.iter().position(|held| *held == query);
                match read_back {
                    Some(at) => {
                        self.to_read_back.remove(at);
                    }
                    None => self.asked.push(query),
                }
            }
            Command::Set(change) => {
                self.held.retain(|held| *held != change);
                keep_latest(&mut self.unread, change);
                let query = change.read_back();
                if !self.to_read_back.contains(&query) {
                    self.to_read_back.push(query);
                }
            }
        }
    }

    pub(super) fn give_up(&mut self) {
        self.gave_up = true;
    }
}

fn keep_latest(changes: &mut Vec<Change>, change: Change) {
    let query = change.read_back();
    let same = changes.iter_mut().find(|kept| kept.read_back() == query);
    match same {
        Some(kept) => *kept = change,
        None => changes.push(change),
    }
}

fn other_seq(seq: u8) -> u8 {
    (seq + 1) % SEQUENCES
}
