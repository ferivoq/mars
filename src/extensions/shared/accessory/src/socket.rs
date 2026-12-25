use std::fmt::Debug;
use std::io;
use std::marker::PhantomData;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use tokio::time;

use super::accessory::Deframer;
use super::bluez::Bluetooth;
use super::bluez::Bluez;
use super::bluez::BluezError;
use super::bluez::BluezEvent;
use super::rfcomm::Stream;
use super::serial_port;
use super::transport::Boundary;
use super::transport::Leaving;
use super::transport::NotSetUp;
use super::transport::Stack;
use super::transport::Target;
use super::transport::Transport;
use super::transport::Unopened;
use super::transport::Unwritten;

const READ_BYTES: usize = 1024;
pub(crate) const WRITE_WITHIN: Duration = Duration::from_secs(2);

pub struct Socket<D> {
    deframer: PhantomData<D>,
}

#[derive(Clone, Copy, Debug)]
pub struct Services {
    uuids: &'static [&'static str],
    profile_path: &'static str,
}

impl Services {
    #[must_use]
    pub const fn named(uuids: &'static [&'static str], profile_path: &'static str) -> Services {
        assert!(!uuids.is_empty(), "an accessory names its service");
        Services {
            uuids,
            profile_path,
        }
    }

    #[must_use]
    pub fn uuids(self) -> &'static [&'static str] {
        self.uuids
    }

    #[must_use]
    pub(crate) fn linked_through(self, listed: &[String]) -> &'static str {
        let named = self
            .uuids
            .iter()
            .find(|service| listed.iter().any(|uuid| uuid.eq_ignore_ascii_case(service)));
        named.copied().unwrap_or(self.uuids[0])
    }
}

pub struct Reading<D> {
    stream: Arc<Stream>,
    deframer: D,
}

impl<D> Transport for Socket<D>
where
    D: Deframer,
    D::Item: Debug + Send + 'static,
{
    type Named = Services;
    type Message = D::Item;
    type Frame = [u8];
    type Handle = OwnedFd;
    type Open = Arc<Stream>;
    type Source = Reading<D>;
    type Bluez = Bluez;

    const LINK_ENDS_WHEN_UNWANTED: bool = false;

    async fn bluez(
        services: Services,
        events: UnboundedSender<BluezEvent>,
    ) -> Result<Bluez, BluezError> {
        Bluez::with_profiles(services.uuids, services.profile_path, events).await
    }

    fn follow(socket: OwnedFd) -> io::Result<(Arc<Stream>, Reading<D>)> {
        let stream = Arc::new(Stream::new(socket)?);
        let reading = Reading {
            stream: Arc::clone(&stream),
            deframer: D::default(),
        };
        Ok((stream, reading))
    }

    async fn next(reading: &mut Reading<D>) -> io::Result<Option<D::Item>> {
        let mut read = [0; READ_BYTES];
        loop {
            if let Some(message) = reading.deframer.next() {
                return Ok(Some(message));
            }
            match reading.stream.read(&mut read).await? {
                0 => return Ok(None),
                count => reading.deframer.received(&read[..count]),
            }
        }
    }
}

impl<D, B> Boundary<Socket<D>> for B
where
    D: Deframer,
    D::Item: Debug + Send + 'static,
    B: Bluetooth,
{
    type Stack = B;

    fn stack(self) -> B {
        self
    }
}

impl<D, B> Stack<Socket<D>> for B
where
    D: Deframer,
    D::Item: Debug + Send + 'static,
    B: Bluetooth,
{
    async fn uuids(&self, device: &str) -> Result<Vec<String>, BluezError> {
        Bluetooth::uuids(self, device).await
    }

    async fn open(&self, target: Target<'_, Services>) -> Result<Option<OwnedFd>, Unopened> {
        let service = target.named.linked_through(target.uuids);
        let opened = if serial_port::is_the_service(service) {
            self.open_serial_port(target.device).await.map(Some)
        } else {
            let connected = self.connect_profile(target.device, service).await;
            connected.map(|()| None)
        };
        opened.map_err(|error| Unopened::Failed(error.to_string()))
    }

    async fn write(&self, stream: &Arc<Stream>, frame: &[u8]) -> Result<(), Unwritten> {
        match time::timeout(WRITE_WITHIN, stream.write_frame(frame)).await {
            Ok(written) => Ok(written?),
            Err(_) => Err(Unwritten::TookNothing(WRITE_WITHIN)),
        }
    }

    async fn set_up(&self, _device: &str, _services: Services) -> Result<(), NotSetUp> {
        Ok(())
    }

    async fn let_go(&self, target: Target<'_, Services>, leaving: Leaving) {
        let service = target.named.linked_through(target.uuids);
        let profile_link_wanted = leaving == Leaving::Stopped { link_wanted: true }
            && !serial_port::is_the_service(service);
        if !profile_link_wanted {
            return;
        }
        if let Err(error) = self.disconnect_profile(target.device, service).await {
            log::info!(
                "{}: ending the link to the accessory: {error}",
                target.device
            );
        }
    }

    async fn stop(&self) {
        if let Err(error) = self.unregister_profiles().await {
            log::warn!("unregistering the accessory's profiles: {error}");
        }
    }
}
