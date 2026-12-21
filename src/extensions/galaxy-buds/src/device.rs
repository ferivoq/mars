use std::io;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;
use tokio::time;
use tokio::time::Instant;

use super::bluez::Bluetooth;
use super::buds::Buds;
use super::forbidden::NeverSent;
use super::link;
use super::link::Attempt;
use super::link::LinkEvent;
use super::message::Request;
use super::model::Model;
use super::rfcomm::Stream;

const WRITE_WITHIN: Duration = Duration::from_secs(2);

#[derive(Debug, Error)]
pub(super) enum NotSent {
    #[error(transparent)]
    Forbidden(#[from] NeverSent),
    #[error("no link to the earbuds")]
    NoLink,
    #[error("writing to the earbuds: {0}")]
    StreamBroke(io::Error),
    #[error("the earbuds took nothing for {} s", WRITE_WITHIN.as_secs())]
    TookNothing,
}

pub(super) struct Device {
    attempt: Option<u64>,
    product: String,
    pub buds: Buds,
    stream: Option<Arc<Stream>>,
    tasks: JoinSet<()>,
}

impl Device {
    #[must_use]
    pub(super) fn is_on(&self, attempt: &Attempt) -> bool {
        self.attempt == Some(attempt.serial)
    }

    pub(super) async fn send(&mut self, request: Request) -> Result<(), NotSent> {
        let frame = request.frame()?;
        let stream = self.stream.as_ref().ok_or(NotSent::NoLink)?;
        let written = time::timeout(WRITE_WITHIN, stream.write_frame(&frame)).await;
        match written {
            Ok(Ok(())) => {
                self.buds.sent(request);
                Ok(())
            }
            Ok(Err(error)) => {
                self.end_link(Instant::now());
                Err(NotSent::StreamBroke(error))
            }
            Err(_) => Err(NotSent::TookNothing),
        }
    }

    pub(super) async fn ask_details(&mut self) -> Result<(), NotSent> {
        for detail in self.buds.details_to_ask() {
            let sent = self.send(Request::Ask(detail)).await;
            if matches!(sent, Err(NotSent::TookNothing)) {
                self.buds.ask_no_more_details();
            }
            sent?;
        }
        Ok(())
    }

    pub(super) fn end_link(&mut self, now: Instant) {
        self.close();
        self.buds.link_lost(now);
    }

    pub(super) fn disconnect(&mut self) {
        self.close();
        self.buds.disconnected();
    }

    fn close(&mut self) {
        self.tasks.abort_all();
        self.attempt = None;
        self.stream = None;
    }
}

pub(super) struct Links<B> {
    bluez: B,
    attempts: u64,
    events: UnboundedSender<LinkEvent>,
}

impl<B: Bluetooth> Links<B> {
    #[must_use]
    pub(super) fn new(bluez: B, events: UnboundedSender<LinkEvent>) -> Links<B> {
        Links {
            bluez,
            attempts: 0,
            events,
        }
    }

    #[must_use]
    pub(super) fn bluez(&self) -> &B {
        &self.bluez
    }

    fn next_attempt(&mut self, device: &str) -> Attempt {
        self.attempts += 1;
        Attempt {
            device: device.to_string(),
            serial: self.attempts,
        }
    }

    pub(super) fn connect(&mut self, device: &str, product: String) -> Device {
        let mut entry = Device {
            attempt: None,
            buds: Buds::connecting(Model::known(None, &product)),
            product,
            stream: None,
            tasks: JoinSet::new(),
        };
        self.open(device, &mut entry);
        entry
    }

    pub(super) fn open(&mut self, device: &str, entry: &mut Device) {
        let attempt = self.next_attempt(device);
        entry.attempt = Some(attempt.serial);
        let opening = link::open(
            self.bluez.clone(),
            attempt,
            entry.product.clone(),
            self.events.clone(),
        );
        entry.tasks.spawn(opening);
    }

    pub(super) fn follow(
        &mut self,
        device: &str,
        entry: &mut Device,
        socket: OwnedFd,
    ) -> io::Result<()> {
        let stream = Arc::new(Stream::new(socket)?);
        entry.tasks.abort_all();
        let attempt = self.next_attempt(device);
        entry.attempt = Some(attempt.serial);
        let listening = link::listen(Arc::clone(&stream), attempt, self.events.clone());
        entry.tasks.spawn(listening);
        entry.stream = Some(stream);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
