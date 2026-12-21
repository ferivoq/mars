use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::Reader;

const RING_SOUND: &str = "phone-incoming-call";
const RING_EVERY: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(super) struct Ringer {
    call: Option<String>,
    next: Option<Instant>,
}

impl Ringer {
    pub(super) fn next_due(&self) -> Option<Instant> {
        self.next
    }

    fn follow(&mut self, ringing: Option<String>, now: Instant) -> bool {
        if ringing == self.call {
            return false;
        }
        self.next = ringing.as_ref().map(|_| now + RING_EVERY);
        let starts = ringing.is_some();
        self.call = ringing;
        starts
    }

    fn due(&mut self, now: Instant) -> bool {
        match self.next {
            Some(at) if at <= now => {
                self.next = Some(now + RING_EVERY);
                true
            }
            _ => false,
        }
    }
}

pub(super) fn ringing_of(call: &Value) -> Option<String> {
    let text = |key| call.get(key).and_then(Value::as_str).unwrap_or_default();
    (text("state") == "ringing").then(|| format!("{}|{}", text("service"), text("id")))
}

impl Reader {
    pub(super) fn ring_for(&mut self, ringing: Option<String>) {
        if self.ringer.follow(ringing, Instant::now()) {
            self.ring();
        }
    }

    pub(super) fn ring_due(&mut self, now: Instant) {
        if self.ringer.due(now) {
            self.ring();
        }
    }

    fn ring(&self) {
        if self.pauses.dnd {
            return;
        }
        if !self
            .ctx
            .hub
            .tell("sounds", "sounds.play", json!({"event": RING_SOUND}))
        {
            log::debug!("inbox: no sounds module to ring with");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ringing(id: &str) -> Value {
        json!({"on": true, "service": "Phone", "id": id, "state": "ringing"})
    }

    #[test]
    fn a_call_rings_once_as_it_comes_and_again_while_it_rings() {
        let mut ringer = Ringer::default();
        let now = Instant::now();
        assert!(ringer.follow(ringing_of(&ringing("a")), now));
        assert!(!ringer.follow(ringing_of(&ringing("a")), now));
        assert!(!ringer.due(now + RING_EVERY / 2));
        assert!(ringer.due(now + RING_EVERY));
        assert!(!ringer.due(now + RING_EVERY));
    }

    #[test]
    fn answering_or_ending_stops_the_ring_and_a_new_call_rings_afresh() {
        let mut ringer = Ringer::default();
        let now = Instant::now();
        ringer.follow(ringing_of(&ringing("a")), now);
        let active = json!({"on": true, "service": "Phone", "id": "a", "state": "active"});
        assert!(!ringer.follow(ringing_of(&active), now));
        assert_eq!(ringer.next_due(), None);
        assert!(!ringer.follow(ringing_of(&json!({"on": false})), now));
        assert!(ringer.follow(ringing_of(&ringing("b")), now));
    }
}
