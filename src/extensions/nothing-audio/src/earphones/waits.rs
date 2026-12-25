use std::time::Duration;

use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use tokio::time::Instant;

use super::Earphones;
use crate::message::Query;

pub(super) const BATTERY_ANSWERS_WITHIN: Duration = Duration::from_secs(1);
pub(super) const READY_WITHIN: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Waits {
    battery_by: Option<Instant>,
    battery_asked_again: bool,
    ready_by: Option<Instant>,
}

impl Earphones {
    fn is_trying(&self) -> bool {
        matches!(self.link, Link::Trying { .. })
    }

    pub(super) fn asked(&mut self, query: Query, now: Instant) {
        self.reported.asked.push(query);
        self.expect_ready(now);
        let first_battery_ask = query == Query::Battery && !self.reported.waits.battery_asked_again;
        if first_battery_ask && self.is_trying() {
            self.reported.waits.battery_by = Some(now + BATTERY_ANSWERS_WITHIN);
        }
    }

    pub(super) fn expect_ready(&mut self, now: Instant) {
        if self.is_trying() && self.reported.waits.ready_by.is_none() {
            self.reported.waits.ready_by = Some(now + READY_WITHIN);
        }
    }

    pub(super) fn next_wait(&self) -> Option<Instant> {
        let waits = self.reported.waits;
        let ack_by = self.reported.sets.ack_by();
        let times = [waits.battery_by, waits.ready_by, ack_by];
        times.into_iter().flatten().min()
    }

    pub(super) fn waited_until(&mut self, now: Instant) {
        self.reported.sets.waited_until(now);
        let waits = &mut self.reported.waits;
        if waits.battery_by.is_some_and(|by| by <= now) {
            waits.battery_by = None;
            waits.battery_asked_again = true;
            self.ask_again(Query::Battery);
        }
        if self.reported.waits.ready_by.is_some_and(|by| by <= now) {
            self.reported.waits.ready_by = None;
            self.give_up_if_trying();
        }
    }

    fn give_up_if_trying(&mut self) {
        if self.is_trying() {
            log::info!("the accessory reported no battery within {READY_WITHIN:?}: not answering");
            self.forget_the_link();
            self.link = Link::Failed;
        }
    }
}
