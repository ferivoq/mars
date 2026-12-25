use std::time::Duration;

use tokio::time::Instant;

use crate::frame::Frame;
use crate::request::Question;

pub(super) const FIRST_ANSWER_WITHIN: Duration = Duration::from_secs(3);
pub(super) const ANSWER_WITHIN: Duration = Duration::from_secs(2);
const FIRST: Question = Question::Version;
const FIRST_ASKED_AT_MOST: u8 = 2;

#[derive(Clone, Copy, Debug)]
struct Timed {
    question: Question,
    at: Instant,
}

#[derive(Debug, Default)]
pub(super) struct Asking {
    asked: Vec<Question>,
    awaited: Option<Timed>,
    answered: Vec<Question>,
    unanswered: Vec<Question>,
    later: Option<Timed>,
    first_asked: u8,
    silent: bool,
    given_up: bool,
}

impl Asking {
    #[must_use]
    pub(super) fn next(&self, plan: &[Question]) -> Option<Question> {
        if self.given_up || self.awaited.is_some() {
            return None;
        }
        let mut plan = plan.iter().copied();
        plan.find(|question| !self.asked.contains(question))
    }

    pub(super) fn sent(&mut self, question: Question, now: Instant) {
        let within = if question == FIRST {
            self.first_asked += 1;
            FIRST_ANSWER_WITHIN
        } else {
            ANSWER_WITHIN
        };
        self.asked.push(question);
        self.awaited = Some(Timed {
            question,
            at: now + within,
        });
    }

    pub(super) fn heard(&mut self, frame: &Frame) -> Option<Question> {
        let awaited = self.awaited?;
        let question = awaited.question;
        if !question.answered_by(frame) {
            return None;
        }
        self.awaited = None;
        self.answered.push(question);
        Some(question)
    }

    pub(super) fn again(&mut self, question: Question) {
        self.not_again(question);
        self.asked.retain(|asked| *asked != question);
    }

    pub(super) fn not_again(&mut self, question: Question) {
        self.later = self.later.filter(|later| later.question != question);
    }

    pub(super) fn again_at(&mut self, question: Question, at: Instant) {
        self.later = Some(Timed { question, at });
    }

    #[must_use]
    pub(super) fn wake_at(&self) -> Option<Instant> {
        let times = [self.awaited, self.later];
        times.into_iter().flatten().map(|timed| timed.at).min()
    }

    pub(super) fn woke(&mut self, now: Instant) {
        if let Some(due) = self.later.filter(|later| later.at <= now) {
            self.again(due.question);
        }
        let Some(overdue) = self.awaited.filter(|awaited| awaited.at <= now) else {
            return;
        };
        self.awaited = None;
        if overdue.question != FIRST {
            self.unanswered.push(overdue.question);
        } else if self.first_asked < FIRST_ASKED_AT_MOST {
            self.again(FIRST);
        } else {
            self.silent = true;
        }
    }

    pub(super) fn give_up(&mut self) {
        self.given_up = true;
        self.later = None;
    }

    #[must_use]
    pub(super) fn is_silent(&self) -> bool {
        self.silent
    }

    #[must_use]
    pub(super) fn is_past(&self, question: Question) -> bool {
        self.answered.contains(&question) || self.unanswered.contains(&question)
    }
}
