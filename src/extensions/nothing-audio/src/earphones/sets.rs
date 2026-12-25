use std::time::Duration;

use tokio::time::Instant;

use super::Control;
use crate::frame;
use crate::frame::Frame;
use crate::message;
use crate::message::Numbered;
use crate::message::Request;

pub(super) const ACK_WITHIN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
struct Awaited {
    request: Request,
    fsn: u8,
    by: Instant,
}

#[derive(Debug, Default)]
pub(super) struct Sets {
    last_fsn: u8,
    awaited: Option<Awaited>,
    held: Vec<(Control, Request)>,
}

impl Sets {
    #[must_use]
    pub(super) fn next(&self, request: Request) -> Numbered {
        Numbered {
            fsn: frame::fsn_after(self.last_fsn),
            request,
        }
    }

    #[must_use]
    pub(super) fn numbered(&self, requests: impl Iterator<Item = Request>) -> Vec<Numbered> {
        let mut fsn = self.last_fsn;
        let numbered = requests.map(|request| {
            fsn = frame::fsn_after(fsn);
            Numbered { fsn, request }
        });
        numbered.collect()
    }

    #[must_use]
    pub(super) fn takes_a_set(&self) -> bool {
        self.awaited.is_none() && self.held.is_empty()
    }

    #[must_use]
    pub(super) fn next_held(&self) -> Option<Request> {
        let oldest = self.held.first().map(|(_, request)| *request);
        oldest.filter(|_| self.awaited.is_none())
    }

    pub(super) fn newest_first(&self) -> impl Iterator<Item = Request> {
        let held = self.held.iter().rev().map(|(_, request)| *request);
        held.chain(self.awaited.map(|awaited| awaited.request))
    }

    pub(super) fn hold(&mut self, control: Control, request: Request) {
        self.let_go(control);
        self.held.push((control, request));
    }

    pub(super) fn let_go(&mut self, control: Control) {
        self.held.retain(|(held, _)| *held != control);
    }

    pub(super) fn let_go_of_all(&mut self) {
        self.held.clear();
    }

    pub(super) fn sent(&mut self, numbered: Numbered, now: Instant) {
        self.last_fsn = numbered.fsn;
        let request = numbered.request;
        if matches!(request, Request::Ask(_)) {
            return;
        }
        let held = self.held.iter().position(|(_, held)| *held == request);
        if let Some(at) = held {
            self.held.remove(at);
        }
        self.awaited = Some(Awaited {
            request,
            fsn: numbered.fsn,
            by: now + ACK_WITHIN,
        });
    }

    pub(super) fn heard(&mut self, frame: &Frame) {
        let acknowledged = self.awaited.is_some_and(|awaited| {
            message::acknowledges(frame, awaited.request.command(), awaited.fsn)
        });
        if acknowledged {
            self.awaited = None;
        }
    }

    #[must_use]
    pub(super) fn ack_by(&self) -> Option<Instant> {
        self.awaited.map(|awaited| awaited.by)
    }

    pub(super) fn waited_until(&mut self, now: Instant) {
        if self.awaited.is_some_and(|awaited| awaited.by <= now) {
            log::info!("the accessory acknowledged no set within {ACK_WITHIN:?}: moving on");
            self.awaited = None;
        }
    }
}
