use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::io;
use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::accessory::Accessory;
use super::accessory::NeverSent;
use super::attempt;
use super::attempt::Attempt;
use super::attempt::LinkEvent;
use super::transport::Leaving;
use super::transport::Stack;
use super::transport::Target;
use super::transport::Transport;
use super::transport::Unwritten;

type Frame<A> = <<A as Accessory>::Transport as Transport>::Frame;
type Open<A> = <<A as Accessory>::Transport as Transport>::Open;

#[derive(Debug, Error)]
pub(crate) enum NotSent {
    #[error(transparent)]
    Forbidden(#[from] NeverSent),
    #[error("no link to the accessory")]
    NoLink,
    #[error("writing to the accessory: {0}")]
    StreamBroke(io::Error),
    #[error("the accessory turned it down: {0}")]
    Refused(String),
    #[error("the accessory took nothing for {} s", .0.as_secs())]
    TookNothing(Duration),
}

pub(crate) struct Device<A: Accessory> {
    attempt: Option<u64>,
    pub(crate) accessory: A,
    uuids: Option<Vec<String>>,
    woken: Option<Instant>,
    open: Option<Open<A>>,
    tasks: JoinSet<()>,
}

impl<A: Accessory> Device<A> {
    #[must_use]
    pub(crate) fn is_on(&self, attempt: &Attempt) -> bool {
        self.attempt == Some(attempt.serial)
    }

    #[must_use]
    pub(crate) fn wake_at(&self) -> Option<Instant> {
        let wake_at = self.accessory.wake_at();
        wake_at.filter(|at| self.woken.is_none_or(|woken| *at > woken))
    }

    pub(crate) fn woke(&mut self, now: Instant) {
        self.woken = Some(now);
        self.accessory.woke(now);
        if self.wake_at().is_none() && self.accessory.wake_at().is_some() {
            log::warn!("an accessory asked to be woken again at once; waiting for its next event");
        }
    }

    #[must_use]
    pub(crate) fn is_followed(&self) -> bool {
        self.open.is_some()
    }

    #[must_use]
    pub(crate) fn is_being_set_up(&self) -> bool {
        self.attempt.is_none() && !self.is_followed() && self.accessory.wants_a_link()
    }

    #[must_use]
    pub(crate) fn uuids(&self) -> &[String] {
        self.uuids.as_deref().unwrap_or_default()
    }

    pub(crate) fn services_read(&mut self, uuids: Vec<String>) {
        self.accessory.services_read(&uuids);
        self.uuids = Some(uuids);
    }

    pub(crate) async fn send<B>(&mut self, bluez: &B, request: A::Request) -> Result<(), NotSent>
    where
        B: Stack<A::Transport>,
    {
        let framed = A::framed(request)?;
        let frame = <_ as Borrow<Frame<A>>>::borrow(&framed);
        if A::never_sent(frame) {
            let never_sent = NeverSent(format!("a frame that is never sent: {framed:02x?}"));
            return Err(NotSent::Forbidden(never_sent));
        }
        let open = self.open.as_ref().ok_or(NotSent::NoLink)?;
        match bluez.write(open, frame).await {
            Ok(()) => {
                self.accessory.sent(request);
                Ok(())
            }
            Err(Unwritten::Broke(error)) => {
                self.end_link(Instant::now());
                Err(NotSent::StreamBroke(error))
            }
            Err(Unwritten::Forbidden(never_sent)) => Err(NotSent::Forbidden(never_sent)),
            Err(Unwritten::Refused(why)) => Err(NotSent::Refused(why)),
            Err(Unwritten::TookNothing(within)) => {
                self.accessory.unsure_of(request);
                Err(NotSent::TookNothing(within))
            }
        }
    }

    pub(crate) async fn ask<B>(&mut self, bluez: &B) -> Result<(), NotSent>
    where
        B: Stack<A::Transport>,
    {
        for request in self.accessory.to_ask() {
            let sent = self.send(bluez, request).await;
            if matches!(sent, Err(NotSent::TookNothing(_))) {
                self.accessory.ask_no_more();
            }
            sent?;
        }
        Ok(())
    }

    pub(crate) fn end_link(&mut self, now: Instant) {
        self.close();
        self.accessory.link_lost(now);
    }

    pub(crate) fn disconnect(&mut self) {
        self.close();
        self.accessory.disconnected();
    }

    pub(crate) fn close(&mut self) {
        self.tasks.abort_all();
        self.attempt = None;
        self.open = None;
    }
}

pub(crate) struct Links<B, T: Transport> {
    bluez: B,
    attempts: u64,
    events: UnboundedSender<LinkEvent<T>>,
    setups: JoinSet<()>,
    being_set_up: BTreeSet<String>,
}

impl<B: Stack<T>, T: Transport> Links<B, T> {
    #[must_use]
    pub(crate) fn new(bluez: B, events: UnboundedSender<LinkEvent<T>>) -> Links<B, T> {
        Links {
            bluez,
            attempts: 0,
            events,
            setups: JoinSet::new(),
            being_set_up: BTreeSet::new(),
        }
    }

    #[must_use]
    pub(crate) fn bluez(&self) -> &B {
        &self.bluez
    }

    fn next_attempt(&mut self, device: &str) -> Attempt {
        self.attempts += 1;
        Attempt {
            device: device.to_string(),
            serial: self.attempts,
        }
    }

    pub(crate) fn connect<A>(&mut self, device: &str, product: &str) -> Device<A>
    where
        A: Accessory<Transport = T>,
    {
        let mut entry = Device {
            attempt: None,
            accessory: A::of_product(product),
            uuids: None,
            woken: None,
            open: None,
            tasks: JoinSet::new(),
        };
        self.open(device, &mut entry);
        entry
    }

    pub(crate) fn open<A>(&mut self, device: &str, entry: &mut Device<A>)
    where
        A: Accessory<Transport = T>,
    {
        let attempt = self.next_attempt(device);
        entry.attempt = Some(attempt.serial);
        entry.uuids = None;
        self.read_services(attempt, entry);
    }

    fn read_services<A>(&self, attempt: Attempt, entry: &mut Device<A>)
    where
        A: Accessory<Transport = T>,
    {
        let reading = attempt::read_services(self.bluez.clone(), attempt, self.events.clone());
        entry.tasks.spawn(reading);
    }

    pub(crate) fn open_link<A>(&self, attempt: Attempt, entry: &mut Device<A>)
    where
        A: Accessory<Transport = T>,
    {
        let bluez = self.bluez.clone();
        let uuids = entry.uuids().to_vec();
        let opening = attempt::open(bluez, attempt, A::LINKED_BY, uuids, self.events.clone());
        entry.tasks.spawn(opening);
    }

    pub(crate) fn follow<A>(
        &mut self,
        device: &str,
        entry: &mut Device<A>,
        handle: T::Handle,
    ) -> io::Result<()>
    where
        A: Accessory<Transport = T>,
    {
        let (open, source) = T::follow(handle)?;
        entry.tasks.abort_all();
        let attempt = self.next_attempt(device);
        entry.attempt = Some(attempt.serial);
        let listening = attempt::listen::<T>(source, attempt.clone(), self.events.clone());
        entry.tasks.spawn(listening);
        entry.open = Some(open);
        if entry.uuids.is_none() {
            self.read_services(attempt, entry);
        }
        Ok(())
    }

    pub(crate) fn set_up(&mut self, device: &str, named: T::Named) {
        if !self.being_set_up.insert(device.to_string()) {
            return;
        }
        let bluez = self.bluez.clone();
        let setting_up = attempt::set_up(bluez, device.to_string(), named, self.events.clone());
        self.setups.spawn(setting_up);
    }

    pub(crate) fn set_up_ended(&mut self, device: &str) {
        self.being_set_up.remove(device);
        while self.setups.try_join_next().is_some() {}
    }

    pub(crate) async fn let_go<A>(&self, device: &str, entry: &Device<A>, leaving: Leaving)
    where
        A: Accessory<Transport = T>,
    {
        let target = Target {
            device,
            named: A::LINKED_BY,
            uuids: entry.uuids(),
        };
        self.bluez.let_go(target, leaving).await;
    }

    pub(crate) async fn stop(&mut self) {
        self.setups.shutdown().await;
        self.bluez.stop().await;
    }
}

#[cfg(test)]
mod tests;
