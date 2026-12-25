#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the argument a profile method ignores"
)]

mod shared;

use std::collections::HashMap;
use std::future;
use std::os::fd::OwnedFd;
use std::pin::Pin;
use std::time::Duration;

use mars_ext::util::send_if_listening;
use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time;
use zbus::Connection;
use zbus::Message;
use zbus::fdo;
use zbus::fdo::DBusProxy;
use zbus::fdo::NameOwnerChangedStream;
use zbus::message::Header;
use zbus::names::BusName;
use zbus::zvariant;
use zbus::zvariant::ObjectPath;
use zbus::zvariant::OwnedObjectPath;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

pub(crate) use shared::Watched;
pub(crate) use shared::property;
pub(crate) use shared::uuids;
pub(crate) use shared::watched;

use super::serial_port;
use super::serial_port::Address;
use super::serial_port::SerialPortError;

pub(crate) const BLUEZ: &str = "org.bluez";
pub(crate) const NAME_ARGUMENT: u8 = 0;
const PROFILE_MANAGER_PATH: &str = "/org/bluez";
const PROFILE_MANAGER: &str = "org.bluez.ProfileManager1";
pub(crate) const DEVICE: &str = "org.bluez.Device1";
pub(crate) const ADAPTER: &str = "org.bluez.Adapter1";
pub(crate) const CLASSIC_LINK: &str = "org.bluez.Bearer.BREDR1";
pub(crate) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(5);
pub(crate) const CONNECT_WITHIN: Duration = Duration::from_secs(30);

#[derive(Debug, Error)]
pub enum BluezError {
    #[error("{0}")]
    Bus(#[from] zbus::Error),
    #[error("BlueZ gave no answer within {} s", .0.as_secs())]
    Unanswered(Duration),
    #[error("{0}")]
    SerialPort(#[from] SerialPortError),
    #[error("BlueZ is already doing that")]
    Underway,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum BluezLeft {
    #[error("BlueZ released the profile")]
    ReleasedTheProfile,
    #[error("org.bluez changed hands, and the profile went with its last owner")]
    ChangedHands,
}

pub enum BluezEvent<H = OwnedFd> {
    Opened { device: String, socket: H },
    DisconnectAsked { device: String },
    Left(BluezLeft),
}

pub trait Bluetooth: Clone + Send + Sync + 'static {
    fn uuids(&self, device: &str) -> impl Future<Output = Result<Vec<String>, BluezError>> + Send;

    fn connect_profile(
        &self,
        device: &str,
        service: &str,
    ) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn disconnect_profile(
        &self,
        device: &str,
        service: &str,
    ) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn open_serial_port(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<OwnedFd, BluezError>> + Send;

    fn unregister_profiles(&self) -> impl Future<Output = Result<(), BluezError>> + Send;
}

struct Profile {
    events: UnboundedSender<BluezEvent>,
    bluetoothd: String,
}

impl Profile {
    fn only_from_bluetoothd(&self, header: &Header<'_>) -> fdo::Result<()> {
        let is_bluetoothd = header
            .sender()
            .is_some_and(|sender| sender.as_str() == self.bluetoothd);
        if is_bluetoothd {
            Ok(())
        } else {
            Err(fdo::Error::AccessDenied(
                "only bluetoothd may call this profile".into(),
            ))
        }
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "zbus hands a profile method its header owned"
)]
#[zbus::interface(name = "org.bluez.Profile1")]
impl Profile {
    fn release(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.only_from_bluetoothd(&header)?;
        let released = BluezEvent::Left(BluezLeft::ReleasedTheProfile);
        send_if_listening(&self.events, released);
        Ok(())
    }

    fn new_connection(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        socket: zvariant::OwnedFd,
        _properties: HashMap<String, OwnedValue>,
    ) -> fdo::Result<()> {
        self.only_from_bluetoothd(&header)?;
        let opened = BluezEvent::Opened {
            device: device.into_inner().to_string(),
            socket: OwnedFd::from(socket),
        };
        send_if_listening(&self.events, opened);
        Ok(())
    }

    fn request_disconnection(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
    ) -> fdo::Result<()> {
        self.only_from_bluetoothd(&header)?;
        let device = device.into_inner().to_string();
        send_if_listening(&self.events, BluezEvent::DisconnectAsked { device });
        Ok(())
    }
}

#[derive(Clone)]
pub struct Bluez {
    bus: Connection,
    profile_paths: Vec<String>,
}

impl Bluez {
    async fn unregister_profile(&self, profile_path: &str) -> Result<(), BluezError> {
        let path = ObjectPath::try_from(profile_path).map_err(zbus::Error::from)?;
        let unregister = self.bus.call_method(
            Some(BLUEZ),
            PROFILE_MANAGER_PATH,
            Some(PROFILE_MANAGER),
            "UnregisterProfile",
            &path,
        );
        answered(ANSWER_WITHIN, unregister).await?;
        Ok(())
    }

    pub(crate) async fn with_profiles(
        services: &[&str],
        profile_path: &str,
        events: UnboundedSender<BluezEvent>,
    ) -> Result<Bluez, BluezError> {
        let Watched { bus, names, owners } = watched().await?;
        let bluetoothd = answered(ANSWER_WITHIN, owner_of_bluez(&names)).await?;
        let mut profile_paths = Vec::with_capacity(services.len());
        for (index, service) in services.iter().enumerate() {
            if serial_port::is_the_service(service) {
                continue;
            }
            let path = format!("{profile_path}/{index}");
            let profile = Profile {
                events: events.clone(),
                bluetoothd: bluetoothd.clone(),
            };
            bus.object_server().at(path.as_str(), profile).await?;
            register_profile(&bus, &path, service).await?;
            profile_paths.push(path);
        }
        tokio::spawn(told_when_bluez_changes_hands(owners, events));
        Ok(Bluez { bus, profile_paths })
    }

    async fn device_property(&self, device: &str, name: &str) -> Result<OwnedValue, BluezError> {
        property(&self.bus, device, (DEVICE, name)).await
    }

    async fn address_at(&self, path: &str, interface: &str) -> Result<Address, BluezError> {
        let address = property(&self.bus, path, (interface, "Address")).await?;
        let address = String::try_from(address).map_err(zbus::Error::from)?;
        let read = Address::of_property(&address);
        read.ok_or_else(|| SerialPortError::NoAddress(address).into())
    }

    async fn is_connected(&self, device: &str) -> Result<bool, BluezError> {
        let connected = property(&self.bus, device, (CLASSIC_LINK, "Connected")).await?;
        Ok(bool::try_from(connected).map_err(zbus::Error::from)?)
    }

    async fn adapter_address(&self, device: &str) -> Result<Address, BluezError> {
        let adapter = self.device_property(device, "Adapter").await?;
        let adapter = OwnedObjectPath::try_from(adapter).map_err(zbus::Error::from)?;
        self.address_at(adapter.as_str(), ADAPTER).await
    }

    async fn device_call(
        &self,
        device: &str,
        method: &str,
        service: &str,
    ) -> zbus::Result<Message> {
        self.bus
            .call_method(Some(BLUEZ), device, Some(DEVICE), method, &service)
            .await
    }
}

impl Bluetooth for Bluez {
    async fn uuids(&self, device: &str) -> Result<Vec<String>, BluezError> {
        uuids(&self.bus, device).await
    }

    async fn connect_profile(&self, device: &str, service: &str) -> Result<(), BluezError> {
        let connect = self.device_call(device, "ConnectProfile", service);
        answered(CONNECT_WITHIN, connect).await?;
        Ok(())
    }

    async fn disconnect_profile(&self, device: &str, service: &str) -> Result<(), BluezError> {
        let disconnect = self.device_call(device, "DisconnectProfile", service);
        answered(ANSWER_WITHIN, disconnect).await?;
        Ok(())
    }

    async fn open_serial_port(&self, device: &str) -> Result<OwnedFd, BluezError> {
        serial_port::only_while_connected(self.is_connected(device).await?)?;
        let address = self.address_at(device, DEVICE).await?;
        let adapter = self.adapter_address(device).await?;
        let opening = serial_port::open(adapter, address);
        match time::timeout(CONNECT_WITHIN, opening).await {
            Ok(opened) => Ok(opened?),
            Err(_) => Err(SerialPortError::NotInTime(CONNECT_WITHIN).into()),
        }
    }

    async fn unregister_profiles(&self) -> Result<(), BluezError> {
        let mut first_failure = None;
        for profile_path in &self.profile_paths {
            if let Err(error) = self.unregister_profile(profile_path).await {
                log::warn!("unregistering {profile_path}: {error}");
                first_failure.get_or_insert(error);
            }
        }
        first_failure.map_or(Ok(()), Err)
    }
}

async fn register_profile(bus: &Connection, path: &str, service: &str) -> Result<(), BluezError> {
    let options = HashMap::from([
        ("Role", Value::from("client")),
        ("AutoConnect", Value::from(false)),
    ]);
    let path = ObjectPath::try_from(path).map_err(zbus::Error::from)?;
    let registration = (path, service, options);
    let register = bus.call_method(
        Some(BLUEZ),
        PROFILE_MANAGER_PATH,
        Some(PROFILE_MANAGER),
        "RegisterProfile",
        &registration,
    );
    answered(ANSWER_WITHIN, register).await?;
    Ok(())
}

pub(crate) async fn told_when_bluez_changes_hands<H>(
    mut owners: NameOwnerChangedStream,
    events: UnboundedSender<BluezEvent<H>>,
) {
    use zbus::export::futures_core::Stream;

    let changed = future::poll_fn(|context| Pin::new(&mut owners).poll_next(context));
    tokio::select! {
        _ = changed => send_if_listening(&events, BluezEvent::Left(BluezLeft::ChangedHands)),
        () = events.closed() => {}
    }
}

async fn owner_of_bluez(names: &DBusProxy<'_>) -> zbus::Result<String> {
    let name = BusName::try_from(BLUEZ)?;
    let owner = names.get_name_owner(name).await?;
    Ok(owner.to_string())
}

pub(crate) async fn answered<T>(
    within: Duration,
    call: impl Future<Output = zbus::Result<T>>,
) -> Result<T, BluezError> {
    match time::timeout(within, call).await {
        Ok(reply) => Ok(reply?),
        Err(_) => Err(BluezError::Unanswered(within)),
    }
}
