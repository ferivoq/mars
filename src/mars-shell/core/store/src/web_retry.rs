use std::time::Duration;
use std::time::Instant;

const WAITS: [Duration; 3] = [
    Duration::from_secs(15),
    Duration::from_mins(1),
    Duration::from_mins(5),
];

#[derive(Default)]
pub(crate) struct WebRetry {
    unreached_in_a_row: usize,
    due: Option<Instant>,
}

impl WebRetry {
    pub(crate) fn unreached(&mut self, now: Instant) {
        let wait = WAITS[self.unreached_in_a_row.min(WAITS.len() - 1)];
        self.unreached_in_a_row += 1;
        self.due = Some(now + wait);
    }

    pub(crate) fn forget(&mut self) {
        *self = WebRetry::default();
    }

    #[must_use]
    pub(crate) fn is_unreached(&self) -> bool {
        self.unreached_in_a_row > 0
    }

    #[must_use]
    pub(crate) fn due_in(&self, now: Instant) -> Option<Duration> {
        Some(self.due?.saturating_duration_since(now))
    }

    #[must_use]
    pub(crate) fn take_due(&mut self, now: Instant) -> bool {
        self.due.take_if(|due| *due <= now).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_miss_waits_longer_up_to_the_last_wait() {
        let start = Instant::now();
        let mut retry = WebRetry::default();
        assert_eq!(retry.due_in(start), None);
        for wait in [WAITS[0], WAITS[1], WAITS[2], WAITS[2]] {
            retry.unreached(start);
            assert_eq!(retry.due_in(start), Some(wait));
            assert!(!retry.take_due(start));
            assert!(retry.take_due(start + wait));
            assert_eq!(retry.due_in(start), None);
            assert!(retry.is_unreached());
        }
        retry.forget();
        assert!(!retry.is_unreached());
        retry.unreached(start);
        assert_eq!(retry.due_in(start), Some(WAITS[0]));
    }
}
