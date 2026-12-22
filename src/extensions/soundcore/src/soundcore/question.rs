use std::time::Duration;

use tokio::time::Instant;

pub(super) const ANSWER_WITHIN: Duration = Duration::from_secs(2);
pub(super) const ASKED_AT_MOST: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StateQuestion {
    Owed { asked: u8 },
    Out { asked: u8, answer_by: Instant },
    Closed,
}

impl Default for StateQuestion {
    fn default() -> StateQuestion {
        StateQuestion::Owed { asked: 0 }
    }
}

impl StateQuestion {
    #[must_use]
    pub(super) fn is_owed(self) -> bool {
        matches!(self, StateQuestion::Owed { .. })
    }

    #[must_use]
    pub(super) fn answer_by(self) -> Option<Instant> {
        match self {
            StateQuestion::Out { answer_by, .. } => Some(answer_by),
            StateQuestion::Owed { .. } | StateQuestion::Closed => None,
        }
    }

    pub(super) fn written(&mut self, now: Instant) {
        if let StateQuestion::Owed { asked } = *self {
            *self = StateQuestion::Out {
                asked: asked + 1,
                answer_by: now + ANSWER_WITHIN,
            };
        }
    }

    pub(super) fn not_taken(&mut self, now: Instant) {
        if self.is_owed() {
            *self = StateQuestion::Out {
                asked: ASKED_AT_MOST,
                answer_by: now,
            };
        }
    }

    pub(super) fn close(&mut self) {
        *self = StateQuestion::Closed;
    }

    #[must_use]
    pub(super) fn given_up_at(&mut self, now: Instant) -> bool {
        let StateQuestion::Out { asked, answer_by } = *self else {
            return false;
        };
        if now < answer_by {
            return false;
        }
        let again = asked < ASKED_AT_MOST;
        *self = if again {
            StateQuestion::Owed { asked }
        } else {
            StateQuestion::Closed
        };
        !again
    }
}
