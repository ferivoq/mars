use std::fmt::Debug;
use std::time::Duration;

use serde_json::Value;
use thiserror::Error;
use tokio::time::Instant;

use super::link::Link;
use super::link::Retry;
use super::refused::Refused;
use super::transport::Transport;

const RETRIES_AT_MOST: u32 = 3;
const FIRST_RETRY_AFTER: Duration = Duration::from_secs(3);
const RETRY_WAIT_GROWTH: u32 = 2;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{0}")]
pub struct NeverSent(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken<R> {
    Write(R),
    Held,
}

pub trait Deframer: Default + Iterator + Send + 'static {
    fn received(&mut self, bytes: &[u8]);
}

pub trait Accessory: Sized + Send + 'static {
    type Transport: Transport;
    type Control: Copy;
    type Request: Copy + Debug + Send + 'static;

    const LINKED_BY: <Self::Transport as Transport>::Named;
    const TOPIC: &'static str;

    fn of_product(product: &str) -> Self;

    fn services_read(&mut self, uuids: &[String]);

    fn told(&mut self, _topic: &str, _value: &Value) {}

    fn link(&self) -> Link;

    fn set_link(&mut self, link: Link);

    fn forget_the_link(&mut self);

    fn received(&mut self, message: &<Self::Transport as Transport>::Message);

    fn to_ask(&self) -> Vec<Self::Request>;

    fn ask_no_more(&mut self);

    fn control(word: &str) -> Option<Self::Control>;

    fn set_request(&self, control: Self::Control, value: &Value) -> Result<Self::Request, Refused>;

    fn ring_request(&self, _on: bool) -> Result<Self::Request, Refused> {
        Err(Refused::NotOnThisModel("ring"))
    }

    fn framed(
        request: Self::Request,
    ) -> Result<<<Self::Transport as Transport>::Frame as ToOwned>::Owned, NeverSent>;

    fn never_sent(frame: &<Self::Transport as Transport>::Frame) -> bool;

    fn sent(&mut self, request: Self::Request);

    fn view(&self) -> Value;

    fn take_set(
        &mut self,
        control: Self::Control,
        value: &Value,
    ) -> Result<Taken<Self::Request>, Refused> {
        self.set_request(control, value).map(Taken::Write)
    }

    #[must_use]
    fn wants_a_link(&self) -> bool {
        matches!(self.link(), Link::Trying { .. } | Link::Ready)
    }

    fn keep_arriving_socket(&mut self) -> bool {
        match self.link() {
            Link::Waiting { retries_made, .. } => {
                self.set_link(Link::Trying { retries_made });
                true
            }
            Link::Disconnected => {
                self.set_link(Link::Trying { retries_made: 0 });
                true
            }
            Link::Trying { .. } | Link::Ready => true,
            Link::NeedsSetup | Link::Failed | Link::Unsupported => false,
        }
    }

    #[must_use]
    fn wake_at(&self) -> Option<Instant> {
        None
    }

    fn woke(&mut self, _now: Instant) {}

    fn followed(&mut self, _now: Instant) {}

    fn page_shown(&mut self) {}

    fn unsure_of(&mut self, _request: Self::Request) {}

    #[must_use]
    fn next_deadline(&self) -> Option<Instant> {
        match self.link() {
            Link::Waiting { retry_at, .. } => Some(retry_at),
            Link::Trying { .. }
            | Link::Disconnected
            | Link::Ready
            | Link::NeedsSetup
            | Link::Failed
            | Link::Unsupported => None,
        }
    }

    fn link_lost(&mut self, now: Instant) {
        let retries_made = match self.link() {
            Link::Trying { retries_made } => retries_made,
            Link::Ready => 0,
            Link::Waiting { .. }
            | Link::Disconnected
            | Link::NeedsSetup
            | Link::Failed
            | Link::Unsupported => return,
        };
        let link = if retries_made < RETRIES_AT_MOST {
            let wait = FIRST_RETRY_AFTER * RETRY_WAIT_GROWTH.pow(retries_made);
            Link::Waiting {
                retries_made,
                retry_at: now + wait,
            }
        } else {
            Link::Failed
        };
        self.forget_the_link();
        self.set_link(link);
    }

    fn disconnected(&mut self) {
        match self.link() {
            Link::Trying { .. } | Link::Waiting { .. } | Link::Ready => {
                self.forget_the_link();
                self.set_link(Link::Disconnected);
            }
            Link::Disconnected | Link::NeedsSetup | Link::Failed | Link::Unsupported => {}
        }
    }

    fn begin_retry_if_due(&mut self, now: Instant) -> bool {
        let Link::Waiting {
            retries_made,
            retry_at,
        } = self.link()
        else {
            return false;
        };
        if now < retry_at {
            return false;
        }
        self.set_link(Link::Trying {
            retries_made: retries_made + 1,
        });
        true
    }

    fn retry(&mut self) -> Result<Retry, Refused> {
        match self.link() {
            Link::Disconnected | Link::Failed => {
                self.set_link(Link::Trying { retries_made: 0 });
                Ok(Retry::Begun)
            }
            Link::Trying { .. } | Link::Waiting { .. } | Link::Ready | Link::NeedsSetup => {
                Ok(Retry::NotNeeded)
            }
            Link::Unsupported => Err(Refused::UnsupportedModel),
        }
    }

    fn begin_set_up(&mut self) -> Result<Retry, Refused> {
        match self.link() {
            Link::NeedsSetup => {
                self.set_link(Link::Trying { retries_made: 0 });
                Ok(Retry::Begun)
            }
            Link::Trying { .. }
            | Link::Waiting { .. }
            | Link::Ready
            | Link::Disconnected
            | Link::Failed => Ok(Retry::NotNeeded),
            Link::Unsupported => Err(Refused::UnsupportedModel),
        }
    }

    fn needs_setup(&mut self) {
        self.forget_the_link();
        self.set_link(Link::NeedsSetup);
    }

    fn set_up_failed(&mut self) {
        self.forget_the_link();
        self.set_link(Link::Failed);
    }
}

#[cfg(test)]
mod tests;
