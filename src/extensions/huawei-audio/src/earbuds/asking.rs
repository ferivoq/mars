use std::mem;
use std::time::Duration;

use tokio::time::Instant;

use crate::frame::Id;
use crate::request::Read;

pub(super) const ANSWER_WITHIN: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Quiet {
    #[default]
    Over,
    NotTimedYet,
    Until(Instant),
}

#[derive(Debug, Default)]
pub(super) struct Asking {
    asked: Vec<Read>,
    owed: Vec<Read>,
    owed_later: Vec<(Read, Instant)>,
    awaited: Option<(Read, Instant)>,
    quiet: Quiet,
    given_up: bool,
}

impl Asking {
    #[must_use]
    pub(super) fn starting(quiet_at_first: bool) -> Asking {
        let quiet = if quiet_at_first {
            Quiet::NotTimedYet
        } else {
            Quiet::Over
        };
        Asking {
            quiet,
            ..Asking::default()
        }
    }

    #[must_use]
    pub(super) fn is_quiet(&self) -> bool {
        self.quiet != Quiet::Over
    }

    #[must_use]
    pub(super) fn next(&self, first_reads: &[Read]) -> Option<Read> {
        if self.given_up || self.is_quiet() || self.awaited.is_some() {
            return None;
        }
        let owed = self.owed.first().copied();
        let mut first_reads = first_reads.iter().copied();
        owed.or_else(|| first_reads.find(|read| !self.asked.contains(read)))
    }

    #[must_use]
    pub(super) fn wake_at(&self) -> Option<Instant> {
        if self.given_up {
            return None;
        }
        let quiet_ends = match self.quiet {
            Quiet::Until(ends) => Some(ends),
            Quiet::Over | Quiet::NotTimedYet => None,
        };
        let answer_due = self.awaited.map(|(_, by)| by);
        let owed_from = self.owed_later.iter().map(|(_, from)| *from);
        owed_from.chain(quiet_ends).chain(answer_due).min()
    }

    pub(super) fn woke(&mut self, now: Instant) -> Option<Read> {
        if matches!(self.quiet, Quiet::Until(ends) if ends <= now) {
            self.quiet = Quiet::Over;
        }
        let unanswered = self.awaited.take_if(|(_, by)| *by <= now);
        let owed_later = mem::take(&mut self.owed_later).into_iter();
        let (due, later): (Vec<_>, Vec<_>) = owed_later.partition(|(_, from)| *from <= now);
        self.owed_later = later;
        for (read, _) in due {
            self.owe(read);
        }
        unanswered.map(|(read, _)| read)
    }

    pub(super) fn keep_quiet_until(&mut self, ends: Instant) {
        self.quiet = Quiet::Until(ends);
    }

    pub(super) fn sent(&mut self, read: Read, now: Instant) {
        if !self.asked.contains(&read) {
            self.asked.push(read);
        }
        self.owed.retain(|owed| *owed != read);
        self.awaited = Some((read, now + ANSWER_WITHIN));
    }

    pub(super) fn heard(&mut self, id: Id) -> Option<Read> {
        let answered = self.awaited.take_if(|(read, _)| read.id() == id);
        answered.map(|(read, _)| read)
    }

    pub(super) fn owe(&mut self, read: Read) {
        if !self.owed.contains(&read) {
            self.owed.push(read);
        }
    }

    pub(super) fn owe_after(&mut self, read: Read, wait: Duration, now: Instant) {
        self.owed_later.retain(|(later, _)| *later != read);
        if wait.is_zero() {
            self.owe(read);
        } else {
            self.owed_later.push((read, now + wait));
        }
    }

    pub(super) fn give_up(&mut self) {
        self.given_up = true;
    }
}
