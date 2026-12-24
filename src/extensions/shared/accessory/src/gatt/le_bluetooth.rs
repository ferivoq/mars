use std::collections::BTreeMap;

use tokio::sync::mpsc::UnboundedReceiver;

use crate::bluez::BluezError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    ClassicConnected,
    LeConnected,
    LeBonded,
    ServicesResolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    ConnectLe,
    DisconnectLe,
    ConnectClassic,
    Connect,
    Disconnect,
    Pair,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Flag {
        flag: Flag,
        on: bool,
    },
    Value {
        characteristic: String,
        value: Vec<u8>,
    },
    Listed,
    SoundUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: String,
    pub uuid: String,
    pub flags: Vec<String>,
}

impl Listed {
    #[must_use]
    pub(crate) fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|listed| listed == flag)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advert {
    pub device: String,
    pub manufacturer_data: BTreeMap<u16, Vec<u8>>,
}

pub trait LeBluetooth: Clone + Send + Sync + 'static {
    fn uuids(&self, device: &str) -> impl Future<Output = Result<Vec<String>, BluezError>> + Send;

    fn address(&self, device: &str) -> impl Future<Output = Result<[u8; 6], BluezError>> + Send;

    fn flag(
        &self,
        device: &str,
        flag: Flag,
    ) -> impl Future<Output = Result<bool, BluezError>> + Send;

    fn has_sound(&self, device: &str) -> impl Future<Output = Result<bool, BluezError>> + Send;

    fn prefers_classic(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<bool, BluezError>> + Send;

    fn prefer_classic(&self, device: &str) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn call(&self, device: &str, call: Call)
    -> impl Future<Output = Result<(), BluezError>> + Send;

    fn changes(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<UnboundedReceiver<Change>, BluezError>> + Send;

    fn characteristics(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<Vec<Listed>, BluezError>> + Send;

    fn subscribe(
        &self,
        characteristic: &str,
    ) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn read(
        &self,
        characteristic: &str,
    ) -> impl Future<Output = Result<Vec<u8>, BluezError>> + Send;

    fn write(
        &self,
        characteristic: &str,
        value: &[u8],
    ) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn adverts_kept(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<Vec<Advert>, BluezError>> + Send;

    fn discover(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<UnboundedReceiver<Advert>, BluezError>> + Send;

    fn stop_discovery(&self) -> impl Future<Output = Result<(), BluezError>> + Send;
}
