#[cfg(any(test, feature = "fake"))]
mod fake_le;
pub(crate) mod le_bluetooth;
mod le_bluez;
mod le_side;
mod opening;
mod owner;
mod reading;
mod set_up;
mod stack;

use std::collections::BTreeMap;
use std::io;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;

#[cfg(any(test, feature = "fake"))]
pub use fake_le::FakeLe;
use le_bluetooth::Change;
use le_bluetooth::Flag;
use le_bluez::LeBluez;
use reading::Reads;
use reading::Wanted;

use super::accessory::NeverSent;
use super::bluez::BluezError;
use super::bluez::BluezEvent;
use super::transport::Transport;

pub struct Gatt;

#[derive(Clone, Copy)]
pub struct Characteristics {
    pub uuids: &'static [&'static str],
    pub is_advert_of: fn(&BTreeMap<u16, Vec<u8>>, [u8; 6]) -> bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Present(Vec<Found>),
    Value {
        characteristic: &'static str,
        value: Vec<u8>,
    },
    ReadFailed {
        characteristic: &'static str,
    },
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact BlueZ gives about a characteristic"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub characteristic: &'static str,
    pub read: bool,
    pub write: bool,
    pub notify: bool,
    pub repeated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    Read(&'static str),
    Write {
        characteristic: &'static str,
        value: Vec<u8>,
    },
}

struct Held {
    found: Found,
    path: String,
}

pub struct Resolved {
    held: Vec<Held>,
    changes: UnboundedReceiver<Change>,
    reads: Reads,
}

pub struct OpenLink {
    held: Vec<Held>,
    wanted: UnboundedSender<Wanted>,
}

impl OpenLink {
    fn held(&self, characteristic: &str, usable: fn(Found) -> bool) -> Result<&Held, NeverSent> {
        let held = self
            .held
            .iter()
            .find(|held| held.found.characteristic == characteristic);
        held.filter(|held| usable(held.found)).ok_or_else(|| {
            NeverSent(format!(
                "the accessory has no {characteristic} to use that way"
            ))
        })
    }
}

pub struct Listening {
    present: Option<Vec<Found>>,
    named: Vec<(String, &'static str)>,
    changes: UnboundedReceiver<Change>,
    read: UnboundedReceiver<Heard>,
}

impl Listening {
    fn value(&self, path: &str, value: Vec<u8>) -> Option<Heard> {
        let named = self.named.iter().find(|(held, _)| held == path);
        named.map(|&(_, characteristic)| Heard::Value {
            characteristic,
            value,
        })
    }
}

impl Transport for Gatt {
    type Named = Characteristics;
    type Message = Heard;
    type Frame = Operation;
    type Handle = Resolved;
    type Open = OpenLink;
    type Source = Listening;
    type Bluez = LeBluez;

    const LINK_ENDS_WHEN_UNWANTED: bool = true;

    async fn bluez(
        _named: Characteristics,
        events: UnboundedSender<BluezEvent<Resolved>>,
    ) -> Result<LeBluez, BluezError> {
        LeBluez::watching(events).await
    }

    fn follow(resolved: Resolved) -> io::Result<(OpenLink, Listening)> {
        let held = resolved.held.iter();
        let listening = Listening {
            present: Some(held.clone().map(|held| held.found).collect()),
            named: held
                .map(|held| (held.path.clone(), held.found.characteristic))
                .collect(),
            changes: resolved.changes,
            read: resolved.reads.heard,
        };
        let open = OpenLink {
            held: resolved.held,
            wanted: resolved.reads.wanted,
        };
        Ok((open, listening))
    }

    async fn next(listening: &mut Listening) -> io::Result<Option<Heard>> {
        if let Some(present) = listening.present.take() {
            return Ok(Some(Heard::Present(present)));
        }
        loop {
            let change = tokio::select! {
                biased;
                Some(heard) = listening.read.recv() => return Ok(Some(heard)),
                change = listening.changes.recv() => change,
            };
            let le_lost = Change::Flag {
                flag: Flag::LeConnected,
                on: false,
            };
            match change {
                Some(Change::Value {
                    characteristic,
                    value,
                }) => {
                    if let Some(heard) = listening.value(&characteristic, value) {
                        return Ok(Some(heard));
                    }
                }
                Some(change) if change == le_lost => return Ok(None),
                Some(Change::Flag { .. } | Change::Listed | Change::SoundUp) => {}
                None => return Ok(None),
            }
        }
    }
}

#[cfg(test)]
mod tests;
