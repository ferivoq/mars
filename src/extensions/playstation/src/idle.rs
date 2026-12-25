use std::time::Duration;

use tokio::time::Instant;

use super::sample::Sample;
use super::settings::TurnOff;

pub(super) const FELT_EVERY: Duration = Duration::from_secs(30);
const MINUTE: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug)]
pub(super) struct Idle {
    since: Instant,
    last: Option<Sample>,
    pub(super) feel_at: Instant,
}

impl Idle {
    #[must_use]
    pub(super) fn starting(now: Instant) -> Idle {
        Idle {
            since: now,
            last: None,
            feel_at: now + FELT_EVERY,
        }
    }

    pub(super) fn asked(&mut self, now: Instant) {
        self.feel_at = now + FELT_EVERY;
    }

    pub(super) fn used(&mut self, now: Instant) {
        self.since = now;
    }

    pub(super) fn felt(&mut self, sample: Option<Sample>, now: Instant) {
        let rested = match (sample, self.last) {
            (Some(sample), Some(last)) => !sample.is_in_use_since(last),
            _ => false,
        };
        self.last = sample;
        if !rested {
            self.since = now;
        }
    }

    #[must_use]
    pub(super) fn is_over(&self, turn_off: TurnOff, now: Instant) -> bool {
        let Some(minutes) = turn_off.minutes() else {
            return false;
        };
        let wait = MINUTE * u32::try_from(minutes).unwrap_or(u32::MAX);
        now.duration_since(self.since) >= wait
    }
}
