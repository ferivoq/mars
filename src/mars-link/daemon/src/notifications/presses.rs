use std::collections::HashMap;
use std::time::Duration;

use tokio::time::Instant;

const ANSWER_LIMIT: Duration = Duration::from_secs(15);

#[derive(PartialEq, Eq, Hash)]
struct Press {
    device: String,
    key: String,
    action: String,
}

impl Press {
    fn of(device: &str, key: &str, action: &str) -> Self {
        Self {
            device: device.to_owned(),
            key: key.to_owned(),
            action: action.to_owned(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Presses {
    unanswered: HashMap<Press, Instant>,
}

impl Presses {
    pub(crate) fn sent(&mut self, device: &str, key: &str, action: &str) {
        let now = Instant::now();
        self.unanswered.retain(|_, due| *due > now);
        self.unanswered
            .insert(Press::of(device, key, action), now + ANSWER_LIMIT);
    }

    pub(crate) fn answered(&mut self, device: &str, key: &str, action: &str) -> bool {
        self.unanswered
            .remove(&Press::of(device, key, action))
            .is_some_and(|due| due > Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use tokio::time;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_press_is_answered_once_and_only_in_time() {
        let mut presses = Presses::default();
        assert!(!presses.answered("tablet", "note", "1"));
        presses.sent("tablet", "note", "1");
        assert!(!presses.answered("phone", "note", "1"));
        assert!(!presses.answered("tablet", "note", "2"));
        assert!(presses.answered("tablet", "note", "1"));
        assert!(!presses.answered("tablet", "note", "1"));
        presses.sent("tablet", "note", "1");
        time::advance(ANSWER_LIMIT).await;
        assert!(!presses.answered("tablet", "note", "1"));
    }

    #[tokio::test(start_paused = true)]
    async fn presses_nobody_answered_are_let_go() {
        let mut presses = Presses::default();
        presses.sent("tablet", "old", "1");
        time::advance(ANSWER_LIMIT).await;
        presses.sent("tablet", "new", "1");
        assert_eq!(presses.unanswered.len(), 1);
    }
}
