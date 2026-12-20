use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::StreamExt;
use mars_link_bluetooth::Linked;
use tokio::task::JoinHandle;
use tokio::time;
use tokio::time::Instant;
use zbus::Connection;
use zbus::MessageStream;

use super::answer::answer;
use super::call::DeviceCall;
use super::lines::Found;
use super::lines::has_gateway;
use super::lines::listed;
use super::lines::matching;
use super::transport;
use super::uplink;
use super::words;
use crate::bluetooth::BluetoothRoute;

pub(super) const REACH_LIMIT: Duration = Duration::from_secs(8);
const LATE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Unreachable,
    SoundStayed,
    Gone,
    OnPhone,
}

impl Failure {
    pub(super) fn note(self) -> &'static str {
        match self {
            Self::Unreachable => words::NO_LINK_NOTE,
            Self::SoundStayed => words::SOUND_STAYED_NOTE,
            Self::Gone => words::ENDED_FIRST_NOTE,
            Self::OnPhone => words::ONLY_ON_PHONE_NOTE,
        }
    }
}

pub(super) struct Here {
    pub(super) device: String,
    pub(super) device_name: String,
    pub(super) key: String,
    pub(super) call: DeviceCall,
    pub(super) address: String,
    pub(super) found: Found,
    pub(super) muted: bool,
    pub(super) connected: bool,
    pub(super) generation: u64,
    pub(super) watcher: Option<JoinHandle<()>>,
}

impl Here {
    pub(super) fn is(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        if let Some(watcher) = &self.watcher {
            watcher.abort();
        }
    }
}

pub(crate) struct Taken {
    pub(crate) found: Found,
    pub(crate) connected: bool,
}

#[derive(Default)]
pub(super) struct Link {
    made: AtomicBool,
    maybe: AtomicBool,
}

impl Link {
    pub(super) fn linked(&self) -> bool {
        self.made.load(Ordering::Relaxed) || self.maybe.load(Ordering::Relaxed)
    }
}

pub(super) struct Whose<'a> {
    pub(super) device: &'a str,
    pub(super) address: &'a str,
    pub(super) number: &'a str,
}

pub(super) async fn take(
    bus: &Connection,
    route: &BluetoothRoute,
    whose: &Whose<'_>,
    link: &Link,
) -> Result<Taken, Failure> {
    let Whose {
        device,
        address,
        number,
    } = *whose;
    route.call_here(device, true);
    match attempt(bus, address, number, route, link).await {
        Ok(found) => Ok(Taken {
            found,
            connected: link.made.load(Ordering::Relaxed),
        }),
        Err(failure) => {
            log::warn!("a call could not be taken on the laptop: {failure:?}");
            drop_link(route, device, address, link.linked()).await;
            Err(failure)
        }
    }
}

pub(super) async fn drop_link(
    route: &BluetoothRoute,
    device: &str,
    address: &str,
    disconnect: bool,
) {
    if disconnect {
        let dropped = transport::bounded(
            "dropping the hands-free link",
            route.disconnect_hands_free(address),
        )
        .await;
        if let Err(error) = dropped {
            log::warn!("{error}");
        }
    }
    route.call_here(device, false);
}

async fn connect(
    route: &BluetoothRoute,
    address: &str,
    deadline: Instant,
    link: &Link,
) -> Result<(), Failure> {
    link.maybe.store(true, Ordering::Relaxed);
    let (route, address) = (route.clone(), address.to_owned());
    let mut started = tokio::spawn(async move { route.connect_hands_free(&address).await });
    let (joined, late) = if let Ok(joined) = time::timeout_at(deadline, &mut started).await {
        (joined, false)
    } else {
        log::warn!("the hands-free connection took too long, waiting for BlueZ's answer");
        let Ok(joined) = time::timeout(LATE_LIMIT, &mut started).await else {
            started.abort();
            return Err(Failure::Unreachable);
        };
        (joined, true)
    };
    match joined {
        Ok(Ok(Linked::Made | Linked::Pending)) => {
            link.made.store(true, Ordering::Relaxed);
            link.maybe.store(false, Ordering::Relaxed);
        }
        Ok(Ok(Linked::Already)) => link.maybe.store(false, Ordering::Relaxed),
        Ok(Err(error)) => {
            log::warn!("the hands-free connection failed: {error}");
            link.maybe.store(false, Ordering::Relaxed);
            return Err(Failure::Unreachable);
        }
        Err(error) => {
            log::warn!("the hands-free connection was lost: {error}");
            return Err(Failure::Unreachable);
        }
    }
    if late {
        Err(Failure::Unreachable)
    } else {
        Ok(())
    }
}

async fn call_shows(
    bus: &Connection,
    added: &mut MessageStream,
    address: &str,
    number: &str,
    deadline: Instant,
) -> Result<Found, Failure> {
    let mut parts = listed(bus).await.unwrap_or_default();
    loop {
        if let Some(found) = matching(&parts, address, number) {
            return Ok(found);
        }
        let more = time::timeout_at(deadline, added.next()).await;
        if !matches!(more, Ok(Some(_))) {
            return Err(if has_gateway(&parts, address) {
                Failure::Gone
            } else {
                Failure::Unreachable
            });
        }
        parts = listed(bus).await.unwrap_or(parts);
    }
}

async fn attempt(
    bus: &Connection,
    address: &str,
    number: &str,
    route: &BluetoothRoute,
    link: &Link,
) -> Result<Found, Failure> {
    let deadline = Instant::now() + REACH_LIMIT;
    let mut added = transport::added(bus).await.map_err(|error| {
        log::warn!("the hands-free calls can't be watched: {error}");
        Failure::Unreachable
    })?;
    let parts = listed(bus).await.unwrap_or_default();
    if matching(&parts, address, number).is_none() && !has_gateway(&parts, address) {
        connect(route, address, deadline, link).await?;
    }
    let found = call_shows(bus, &mut added, address, number, deadline).await?;
    answer(bus, &found).await?;
    if let Err(error) = uplink::set_muted(address, false).await {
        log::debug!("the laptop's mic was not unmuted at the start: {error}");
    }
    Ok(found)
}

pub(super) async fn hang_up_call(bus: &Connection, found: &Found) -> Result<(), String> {
    transport::call_of(bus, &found.call, "Hangup").await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_has_its_own_words() {
        let notes = [
            Failure::Unreachable.note(),
            Failure::SoundStayed.note(),
            Failure::Gone.note(),
            Failure::OnPhone.note(),
        ];
        assert_eq!(
            notes.iter().collect::<std::collections::HashSet<_>>().len(),
            4
        );
    }
}
