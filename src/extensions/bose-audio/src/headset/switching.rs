use std::time::Duration;

use tokio::time::Instant;

use super::Headset;
use super::asking::ANSWER_WITHIN;
use crate::frame::Address;
use crate::frame::Frame;
use crate::frame::Operator;
use crate::request::Question;

pub(super) const READ_AFTER: Duration = Duration::from_millis(500);
pub(super) const READ_AGAIN_AFTER: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Switching {
    index: u8,
    read_again: bool,
}

impl Headset {
    pub(super) fn switching_to(&mut self, index: u8, now: Instant) {
        self.switching = Some(Switching {
            index,
            read_again: true,
        });
        self.asking.again_at(Question::Mode, now + ANSWER_WITHIN);
    }

    pub(super) fn not_switching(&mut self) {
        self.switching = None;
        self.asking.not_again(Question::Mode);
    }

    pub(super) fn acted(&mut self, frame: &Frame) {
        if frame.address != Address::CURRENT_MODE {
            return;
        }
        self.sets_out.retain(|(out, _)| *out != frame.address);
        if frame.operator == Operator::Processing {
            let applied_by = Instant::now() + READ_AFTER;
            self.asking.again_at(Question::Mode, applied_by);
        } else {
            self.asking.again(Question::Mode);
        }
    }

    pub(super) fn mode_read(&mut self) {
        let Some(switching) = self.switching.take() else {
            return;
        };
        let reached = self.heard.mode == Some(switching.index);
        if reached || !switching.read_again {
            return;
        }
        self.switching = Some(Switching {
            read_again: false,
            ..switching
        });
        let surely_applied_by = Instant::now() + READ_AGAIN_AFTER;
        self.asking.again_at(Question::Mode, surely_applied_by);
    }
}
