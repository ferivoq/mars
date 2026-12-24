use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use zbus::Error as BusError;

use crate::bluez::BluezError;
use crate::gatt::le_bluetooth::Advert;
use crate::gatt::le_bluetooth::Call;
use crate::gatt::le_bluetooth::Change;
use crate::gatt::le_bluetooth::Flag;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Quirk {
    ResolvesNever,
    ConnectsUnderway,
    LeStaysDown,
    LeRefused,
    PairFails,
    BondsLate,
    ClassicDropsOnPair,
    DiscoveryFails,
    SoundStaysDown,
}

pub(super) struct Characteristic {
    pub(super) suffix: String,
    pub(super) uuid: String,
    pub(super) flags: Vec<String>,
    pub(super) value: Vec<u8>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) on: Vec<Flag>,
    pub(super) quirks: Vec<Quirk>,
    pub(super) apart: Option<String>,
    pub(super) prefers_classic: bool,
    pub(super) discovering: bool,
    pub(super) characteristics: Vec<Characteristic>,
    pub(super) exported: Option<usize>,
    pub(super) writes_refused: Vec<String>,
    pub(super) reads_failed: Vec<String>,
    pub(super) silent: Vec<String>,
    pub(super) notifies_failed: Vec<String>,
    pub(super) unreachable: Vec<String>,
    pub(super) flaky: Vec<String>,
    pub(super) disconnect_takes: Option<Duration>,
    pub(super) changes: Vec<(String, UnboundedSender<Change>)>,
    pub(super) adverts: Vec<Advert>,
    pub(super) searches: Vec<UnboundedSender<Advert>>,
    pub(super) asked: Vec<String>,
    pub(super) written: Vec<(String, Vec<u8>)>,
}

impl State {
    pub(super) fn note(&mut self, call: &str) {
        self.asked.push(call.to_string());
    }

    pub(super) fn tell(&mut self, device: Option<&str>, change: &Change) {
        self.changes.retain(|(listened, to)| {
            device.is_some_and(|device| device != listened) || to.send(change.clone()).is_ok()
        });
    }

    pub(super) fn set(&mut self, flag: Flag, on: bool) {
        self.on.retain(|held| *held != flag);
        if on {
            self.on.push(flag);
        }
    }

    pub(super) fn turn(&mut self, flag: Flag, on: bool) {
        self.set(flag, on);
        let change = Change::Flag { flag, on };
        match self
            .apart
            .clone()
            .filter(|_| flag != Flag::ClassicConnected)
        {
            Some(apart) => self.tell(Some(&apart), &change),
            None => self.tell(None, &change),
        }
    }

    pub(super) fn is_on(&self, object: &str, flag: Flag) -> bool {
        let is_there = flag == Flag::ClassicConnected || self.has_le_at(object);
        is_there && self.on.contains(&flag)
    }

    pub(super) fn has_le_at(&self, object: &str) -> bool {
        self.apart.as_ref().is_none_or(|apart| apart == object)
    }

    pub(super) fn bring_le_up(&mut self) {
        self.turn(Flag::LeConnected, true);
        if !self.quirks.contains(&Quirk::ResolvesNever) {
            self.turn(Flag::ServicesResolved, true);
        }
    }

    pub(super) fn called(&mut self, object: &str, call: Call) -> Result<(), BluezError> {
        match call {
            Call::ConnectLe | Call::DisconnectLe if !self.has_le_at(object) => {
                Err(failure("org.freedesktop.DBus.Error.UnknownObject"))
            }
            Call::ConnectLe => self.connect_le(),
            Call::DisconnectLe if !self.on.contains(&Flag::LeConnected) => {
                Err(failure("org.bluez.Error.NotConnected"))
            }
            Call::DisconnectLe => {
                self.turn(Flag::LeConnected, false);
                self.turn(Flag::ServicesResolved, false);
                Ok(())
            }
            Call::ConnectClassic => {
                self.note("Connect classic");
                self.turn(Flag::ClassicConnected, true);
                Ok(())
            }
            Call::Connect => self.connect(object),
            Call::Disconnect => {
                self.note(&format!("Disconnect {object}"));
                Ok(())
            }
            Call::Pair => self.pair(object),
        }
    }

    pub(super) fn at(&mut self, path: &str) -> Result<&mut Characteristic, BluezError> {
        let mut characteristics = self.characteristics.iter_mut();
        let found = characteristics.find(|held| path.ends_with(&held.suffix));
        found.ok_or_else(|| failure("no such characteristic"))
    }

    fn connect_le(&mut self) -> Result<(), BluezError> {
        self.note("Connect LE");
        if self.quirks.contains(&Quirk::LeRefused) {
            return Err(failure("le-connection-abort-by-local"));
        }
        if self.quirks.contains(&Quirk::LeStaysDown) {
            return Err(BluezError::Underway);
        }
        self.bring_le_up();
        if self.quirks.contains(&Quirk::ConnectsUnderway) {
            return Err(BluezError::Underway);
        }
        Ok(())
    }

    fn connect(&mut self, object: &str) -> Result<(), BluezError> {
        self.note(&format!("Connect {object}"));
        let flaky = self.flaky.iter().position(|flaky| flaky == object);
        if let Some(flaky) = flaky {
            self.flaky.remove(flaky);
            return Err(failure("le-connection-abort-by-local"));
        }
        if self.unreachable.iter().any(|gone| gone == object) {
            return Err(failure("le-connection-abort-by-local"));
        }
        Ok(())
    }

    fn pair(&mut self, object: &str) -> Result<(), BluezError> {
        self.note(&format!("Pair {object}"));
        let advertised = self.adverts.iter().any(|advert| advert.device == object);
        if !advertised || self.quirks.contains(&Quirk::PairFails) {
            return Err(failure("org.bluez.Error.AuthenticationFailed"));
        }
        if self.is_on(object, Flag::LeBonded) {
            return Err(failure("org.bluez.Error.AlreadyExists"));
        }
        if !self.quirks.contains(&Quirk::BondsLate) {
            self.turn(Flag::LeBonded, true);
        }
        if self.quirks.contains(&Quirk::ClassicDropsOnPair) {
            self.turn(Flag::ClassicConnected, false);
        }
        Ok(())
    }
}

pub(super) fn failure(what: &str) -> BluezError {
    BluezError::Bus(BusError::Failure(what.to_string()))
}
