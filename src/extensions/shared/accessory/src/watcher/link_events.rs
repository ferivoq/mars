use tokio::time::Instant;

use super::Handle;
use super::Message;
use super::Watcher;
use super::ask;
use crate::accessory::Accessory;
use crate::attempt::Attempt;
use crate::attempt::LinkEvent;
use crate::device::Device;
use crate::link::Link;
use crate::transport::Boundary;
use crate::transport::Leaving;
use crate::transport::NotSetUp;
use crate::transport::Transport;

impl<A: Accessory, B: Boundary<A::Transport>> Watcher<A, B> {
    pub(super) async fn link_changed(&mut self, event: LinkEvent<A::Transport>) {
        match event {
            LinkEvent::ServicesRead { attempt, uuids } => {
                self.services_read(attempt, uuids).await;
            }
            LinkEvent::Opened { attempt, handle } => {
                if self.current(&attempt).is_some() {
                    self.opened(&attempt.device, handle).await;
                }
            }
            LinkEvent::NeedsSetup { attempt } => {
                if let Some(entry) = self.current(&attempt) {
                    entry.close();
                    entry.accessory.needs_setup();
                }
            }
            LinkEvent::SetUp { device, outcome } => self.set_up_ended(&device, outcome),
            LinkEvent::NotOpened { attempt, why } => match self.current(&attempt) {
                Some(entry) if entry.is_followed() => {
                    log::info!("{}: on the open link, {why}", attempt.device);
                }
                Some(_) => {
                    log::warn!("{}: no link to the accessory: {why}", attempt.device);
                    self.link_ended(&attempt.device);
                }
                None => {}
            },
            LinkEvent::Heard { attempt, message } => self.heard(&attempt, &message).await,
            LinkEvent::Closed { attempt } => {
                if self.current(&attempt).is_some() {
                    self.link_ended(&attempt.device);
                }
            }
        }
        self.publish();
    }

    async fn heard(&mut self, attempt: &Attempt, message: &Message<A>) {
        let current = self.devices.get_mut(&attempt.device);
        let Some(entry) = current.filter(|entry| entry.is_on(attempt)) else {
            return;
        };
        entry.accessory.received(message);
        let ends = <A::Transport as Transport>::LINK_ENDS_WHEN_UNWANTED;
        if entry.accessory.wants_a_link() || !ends {
            ask(self.links.bluez(), &attempt.device, entry).await;
            return;
        }
        entry.close();
        let leaving = Leaving::NotWanted;
        self.links.let_go(&attempt.device, entry, leaving).await;
    }

    async fn services_read(&mut self, attempt: Attempt, uuids: Vec<String>) {
        let Some(entry) = self
            .devices
            .get_mut(&attempt.device)
            .filter(|entry| entry.is_on(&attempt))
        else {
            return;
        };
        entry.services_read(uuids);
        if entry.accessory.link() == Link::Unsupported {
            entry.close();
        } else if entry.is_followed() {
            ask(self.links.bluez(), &attempt.device, entry).await;
        } else {
            self.links.open_link(attempt, entry);
        }
    }

    fn current(&mut self, attempt: &Attempt) -> Option<&mut Device<A>> {
        self.devices
            .get_mut(&attempt.device)
            .filter(|entry| entry.is_on(attempt))
    }

    pub(super) async fn opened(&mut self, device: &str, handle: Handle<A>) {
        let Some(entry) = self.devices.get_mut(device) else {
            return;
        };
        if !entry.accessory.keep_arriving_socket() {
            return;
        }
        if entry.is_followed() {
            entry.accessory.forget_the_link();
            entry.accessory.set_link(Link::Trying { retries_made: 0 });
        }
        match self.links.follow(device, entry, handle) {
            Ok(()) => {
                entry.accessory.followed(Instant::now());
                ask(self.links.bluez(), device, entry).await;
            }
            Err(error) => {
                log::warn!("{device}: the link to the accessory can't be followed: {error}");
                entry.end_link(Instant::now());
            }
        }
    }

    fn set_up_ended(&mut self, device: &str, outcome: Result<(), NotSetUp>) {
        self.links.set_up_ended(device);
        let entry = self.devices.get_mut(device);
        let Some(entry) = entry.filter(|entry| entry.is_being_set_up()) else {
            return;
        };
        match outcome {
            Ok(()) => self.links.open(device, entry),
            Err(why) => {
                log::warn!("{device}: setting the accessory up: {why}");
                entry.accessory.set_up_failed();
            }
        }
    }

    fn link_ended(&mut self, device: &str) {
        if let Some(entry) = self.devices.get_mut(device) {
            entry.end_link(Instant::now());
        }
    }
}
