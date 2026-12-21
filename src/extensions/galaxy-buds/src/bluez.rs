#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the argument a profile method ignores"
)]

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

use super::link::LinkEvent;
use super::model;

const BLUEZ: &str = "org.bluez";
const NAME_ARGUMENT: u8 = 0;
const PROFILE_MANAGER_PATH: &str = "/org/bluez";
const PROFILE_MANAGER: &str = "org.bluez.ProfileManager1";
const DEVICE: &str = "org.bluez.Device1";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PROFILE_PATH: &str = "/com/marslinux/ext/galaxy_buds/profile";
const SERVICE: &str = "2e73a4ad-332d-41fc-90e2-16bef06523f2";
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
const CONNECT_WITHIN: Duration = Duration::from_secs(30);

#[derive(Debug, Error)]
pub(super) enum BluezError {
    #[error("{0}")]
    Bus(#[from] zbus::Error),
    #[error("BlueZ gave no answer within {} s", .0.as_secs())]
    Unanswered(Duration),
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub(super) enum BluezLeft {
    #[error("BlueZ released the earbuds' profile")]
    ReleasedTheProfile,
    #[error("org.bluez changed hands, and the earbuds' profile went with its last owner")]
    ChangedHands,
}

pub(super) trait Bluetooth: Clone + Send + Sync + 'static {
    fn model_id(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<Option<u16>, BluezError>> + Send;

    fn connect_profile(&self, device: &str) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn disconnect_profile(
        &self,
        device: &str,
    ) -> impl Future<Output = Result<(), BluezError>> + Send;

    fn unregister_profile(&self) -> impl Future<Output = Result<(), BluezError>> + Send;
}

struct Profile {
    events: UnboundedSender<LinkEvent>,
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
                "only bluetoothd may call the earbuds' profile".into(),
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
        let released = LinkEvent::BluezLeft(BluezLeft::ReleasedTheProfile);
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
        let opened = LinkEvent::Opened {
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
        send_if_listening(&self.events, LinkEvent::DisconnectAsked { device });
        Ok(())
    }
}

#[derive(Clone)]
pub(super) struct Bluez {
    bus: Connection,
}

impl Bluez {
    pub(super) async fn with_profile(
        events: UnboundedSender<LinkEvent>,
    ) -> Result<Bluez, BluezError> {
        let bus = Connection::system().await?;
        let names = answered(ANSWER_WITHIN, DBusProxy::new(&bus)).await?;
        let of_bluez = [(NAME_ARGUMENT, BLUEZ)];
        let owners = names.receive_name_owner_changed_with_args(&of_bluez);
        let owners = answered(ANSWER_WITHIN, owners).await?;
        let bluetoothd = answered(ANSWER_WITHIN, owner_of_bluez(&names)).await?;
        let profile = Profile {
            events: events.clone(),
            bluetoothd,
        };
        bus.object_server().at(PROFILE_PATH, profile).await?;
        let options = HashMap::from([
            ("Role", Value::from("client")),
            ("AutoConnect", Value::from(false)),
        ]);
        let registration = (profile_path(), SERVICE, options);
        let register = bus.call_method(
            Some(BLUEZ),
            PROFILE_MANAGER_PATH,
            Some(PROFILE_MANAGER),
            "RegisterProfile",
            &registration,
        );
        answered(ANSWER_WITHIN, register).await?;
        tokio::spawn(told_when_bluez_changes_hands(owners, events));
        Ok(Bluez { bus })
    }

    async fn device_property(&self, device: &str, name: &str) -> Result<OwnedValue, BluezError> {
        let property = (DEVICE, name);
        let get = self
            .bus
            .call_method(Some(BLUEZ), device, Some(PROPERTIES), "Get", &property);
        let reply = answered(ANSWER_WITHIN, get).await?;
        let body = reply.body();
        Ok(body.deserialize::<OwnedValue>()?)
    }

    async fn device_call(&self, device: &str, method: &str) -> zbus::Result<Message> {
        self.bus
            .call_method(Some(BLUEZ), device, Some(DEVICE), method, &SERVICE)
            .await
    }
}

impl Bluetooth for Bluez {
    async fn model_id(&self, device: &str) -> Result<Option<u16>, BluezError> {
        let uuids = self.device_property(device, "UUIDs").await?;
        let uuids: Vec<String> = uuids.try_into().map_err(zbus::Error::from)?;
        Ok(model::id_in_uuids(&uuids))
    }

    async fn connect_profile(&self, device: &str) -> Result<(), BluezError> {
        answered(CONNECT_WITHIN, self.device_call(device, "ConnectProfile")).await?;
        Ok(())
    }

    async fn disconnect_profile(&self, device: &str) -> Result<(), BluezError> {
        answered(ANSWER_WITHIN, self.device_call(device, "DisconnectProfile")).await?;
        Ok(())
    }

    async fn unregister_profile(&self) -> Result<(), BluezError> {
        let path = profile_path();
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
}

async fn told_when_bluez_changes_hands(
    mut owners: NameOwnerChangedStream,
    events: UnboundedSender<LinkEvent>,
) {
    use zbus::export::futures_core::Stream;

    let changed = future::poll_fn(|context| Pin::new(&mut owners).poll_next(context));
    tokio::select! {
        _ = changed => send_if_listening(&events, LinkEvent::BluezLeft(BluezLeft::ChangedHands)),
        () = events.closed() => {}
    }
}

fn profile_path() -> ObjectPath<'static> {
    ObjectPath::from_static_str_unchecked(PROFILE_PATH)
}

async fn owner_of_bluez(names: &DBusProxy<'_>) -> zbus::Result<String> {
    let name = BusName::try_from(BLUEZ)?;
    let owner = names.get_name_owner(name).await?;
    Ok(owner.to_string())
}

async fn answered<T>(
    within: Duration,
    call: impl Future<Output = zbus::Result<T>>,
) -> Result<T, BluezError> {
    match time::timeout(within, call).await {
        Ok(reply) => Ok(reply?),
        Err(_) => Err(BluezError::Unanswered(within)),
    }
}
