mod changes;
mod discovery;

use std::collections::HashMap;
use std::future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use zbus::Connection;
use zbus::MatchRule;
use zbus::Message;
use zbus::MessageStream;
use zbus::export::serde::Serialize;
use zbus::match_rule::Builder;
use zbus::message::Type;
use zbus::zvariant::DynamicType;
use zbus::zvariant::OwnedObjectPath;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

use super::le_bluetooth::Advert;
use super::le_bluetooth::Call;
use super::le_bluetooth::Change;
use super::le_bluetooth::Flag;
use super::le_bluetooth::LeBluetooth;
use super::le_bluetooth::Listed;
use crate::bluez;
use crate::bluez::BluezError;
use crate::bluez::BluezEvent;
use crate::bluez::Watched;
use crate::serial_port::Address;
use crate::serial_port::SerialPortError;

const LE_LINK: &str = "org.bluez.Bearer.LE1";
const CHARACTERISTIC: &str = "org.bluez.GattCharacteristic1";
const SOUND: &str = "org.bluez.MediaTransport1";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
const ABSENT: [&str; 4] = [
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownProperty",
    "org.freedesktop.DBus.Error.InvalidArgs",
];

type Properties = HashMap<String, OwnedValue>;
type Interfaces = HashMap<String, Properties>;
type Managed = HashMap<OwnedObjectPath, Interfaces>;

#[derive(Clone)]
pub struct LeBluez {
    bus: Connection,
    discovering: Arc<Mutex<Option<String>>>,
}

impl LeBluez {
    pub(crate) async fn watching<H: Send + 'static>(
        events: UnboundedSender<BluezEvent<H>>,
    ) -> Result<LeBluez, BluezError> {
        let Watched { bus, owners, .. } = bluez::watched().await?;
        tokio::spawn(bluez::told_when_bluez_changes_hands(owners, events));
        Ok(LeBluez {
            bus,
            discovering: Arc::default(),
        })
    }

    async fn asked<B>(
        &self,
        within: Duration,
        path: &str,
        of: (&str, &str),
        body: &B,
    ) -> Result<Message, BluezError>
    where
        B: Serialize + DynamicType + Sync,
    {
        let (interface, method) = of;
        let call = self
            .bus
            .call_method(Some(bluez::BLUEZ), path, Some(interface), method, body);
        bluez::answered(within, call).await
    }

    async fn managed(&self) -> Result<Managed, BluezError> {
        let get = (OBJECT_MANAGER, "GetManagedObjects");
        let reply = self.asked(bluez::ANSWER_WITHIN, "/", get, &()).await?;
        Ok(reply.body().deserialize::<Managed>()?)
    }

    async fn followed(&self, rule: MatchRule<'_>) -> Result<MessageStream, BluezError> {
        let stream = MessageStream::for_match_rule(rule, &self.bus, None);
        bluez::answered(bluez::ANSWER_WITHIN, stream).await
    }
}

impl LeBluetooth for LeBluez {
    async fn uuids(&self, device: &str) -> Result<Vec<String>, BluezError> {
        bluez::uuids(&self.bus, device).await
    }

    async fn address(&self, device: &str) -> Result<[u8; 6], BluezError> {
        let text = bluez::property(&self.bus, device, (bluez::DEVICE, "Address")).await?;
        let text = String::try_from(text).map_err(zbus::Error::from)?;
        let address = Address::of_property(&text).map(Address::in_reading_order);
        address.ok_or_else(|| SerialPortError::NoAddress(text).into())
    }

    async fn flag(&self, device: &str, flag: Flag) -> Result<bool, BluezError> {
        match bluez::property(&self.bus, device, property_of(flag)).await {
            Ok(on) => Ok(bool::try_from(on).map_err(zbus::Error::from)?),
            Err(error) if flag != Flag::ServicesResolved && is_absent(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }

    async fn has_sound(&self, device: &str) -> Result<bool, BluezError> {
        let under = format!("{device}/");
        let managed = self.managed().await?;
        Ok(managed.iter().any(|(path, interfaces)| {
            path.as_str().starts_with(&under) && interfaces.contains_key(SOUND)
        }))
    }

    async fn prefers_classic(&self, device: &str) -> Result<bool, BluezError> {
        let preferred = bluez::property(&self.bus, device, (bluez::DEVICE, "PreferredBearer"));
        match preferred.await {
            Ok(bearer) => {
                let bearer = String::try_from(bearer).map_err(zbus::Error::from)?;
                Ok(bearer == "bredr")
            }
            Err(error) if is_absent(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }

    async fn prefer_classic(&self, device: &str) -> Result<(), BluezError> {
        let set = (bluez::PROPERTIES, "Set");
        let to = (bluez::DEVICE, "PreferredBearer", Value::from("bredr"));
        self.asked(bluez::ANSWER_WITHIN, device, set, &to).await?;
        Ok(())
    }

    async fn call(&self, device: &str, call: Call) -> Result<(), BluezError> {
        let (within, of) = match call {
            Call::ConnectLe => (bluez::CONNECT_WITHIN, (LE_LINK, "Connect")),
            Call::DisconnectLe => (bluez::ANSWER_WITHIN, (LE_LINK, "Disconnect")),
            Call::ConnectClassic => (bluez::CONNECT_WITHIN, (bluez::CLASSIC_LINK, "Connect")),
            Call::Connect => (bluez::CONNECT_WITHIN, (bluez::DEVICE, "Connect")),
            Call::Disconnect => (bluez::ANSWER_WITHIN, (bluez::DEVICE, "Disconnect")),
            Call::Pair => (bluez::CONNECT_WITHIN, (bluez::DEVICE, "Pair")),
        };
        match self.asked(within, device, of, &()).await {
            Ok(_) => Ok(()),
            Err(error) => Err(underway_or(error)),
        }
    }

    async fn changes(&self, device: &str) -> Result<UnboundedReceiver<Change>, BluezError> {
        changes::follow(self, device).await
    }

    async fn characteristics(&self, device: &str) -> Result<Vec<Listed>, BluezError> {
        let under = format!("{device}/");
        let mut listed = Vec::new();
        for (path, mut interfaces) in self.managed().await? {
            if !path.as_str().starts_with(&under) {
                continue;
            }
            let properties = interfaces.remove(CHARACTERISTIC);
            listed.extend(properties.and_then(|properties| characteristic(&path, properties)));
        }
        Ok(listed)
    }

    async fn subscribe(&self, characteristic: &str) -> Result<(), BluezError> {
        let notify = (CHARACTERISTIC, "StartNotify");
        let subscribed = self.asked(bluez::ANSWER_WITHIN, characteristic, notify, &());
        match subscribed.await {
            Ok(_) => Ok(()),
            Err(error) => Err(underway_or(error)),
        }
    }

    async fn read(&self, characteristic: &str) -> Result<Vec<u8>, BluezError> {
        let read = (CHARACTERISTIC, "ReadValue");
        let options: HashMap<&str, Value<'_>> = HashMap::new();
        let reply = self
            .asked(bluez::ANSWER_WITHIN, characteristic, read, &options)
            .await?;
        Ok(reply.body().deserialize::<Vec<u8>>()?)
    }

    async fn write(&self, characteristic: &str, value: &[u8]) -> Result<(), BluezError> {
        let write = (CHARACTERISTIC, "WriteValue");
        let options = HashMap::from([("type", Value::from("request"))]);
        let written = (value, options);
        self.asked(bluez::ANSWER_WITHIN, characteristic, write, &written)
            .await?;
        Ok(())
    }

    async fn adverts_kept(&self, device: &str) -> Result<Vec<Advert>, BluezError> {
        let adapter = discovery::adapter_of(self, device).await?;
        discovery::kept(self, adapter.as_str()).await
    }

    async fn discover(&self, device: &str) -> Result<UnboundedReceiver<Advert>, BluezError> {
        discovery::start(self, device).await
    }

    async fn stop_discovery(&self) -> Result<(), BluezError> {
        discovery::stop(self).await
    }
}

fn property_of(flag: Flag) -> (&'static str, &'static str) {
    match flag {
        Flag::ClassicConnected => (bluez::CLASSIC_LINK, "Connected"),
        Flag::LeConnected => (LE_LINK, "Connected"),
        Flag::LeBonded => (LE_LINK, "Bonded"),
        Flag::ServicesResolved => (bluez::DEVICE, "ServicesResolved"),
    }
}

fn is_absent(error: &BluezError) -> bool {
    let BluezError::Bus(zbus::Error::MethodError(name, ..)) = error else {
        return false;
    };
    ABSENT.contains(&name.as_str())
}

fn underway_or(error: BluezError) -> BluezError {
    let BluezError::Bus(zbus::Error::MethodError(name, detail, _)) = &error else {
        return error;
    };
    let detail = detail.as_deref().unwrap_or_default().to_ascii_lowercase();
    let underway = match name.as_str() {
        "org.bluez.Error.InProgress" | "org.bluez.Error.AlreadyConnected" => true,
        "org.bluez.Error.Failed" => {
            detail.contains("already in progress") || detail.contains("already connected")
        }
        _ => false,
    };
    if underway {
        BluezError::Underway
    } else {
        error
    }
}

fn characteristic(path: &OwnedObjectPath, mut properties: Properties) -> Option<Listed> {
    let uuid = String::try_from(properties.remove("UUID")?).ok()?;
    let flags: Vec<String> = properties.remove("Flags")?.try_into().ok()?;
    Some(Listed {
        path: path.to_string(),
        uuid: uuid.to_ascii_lowercase(),
        flags,
    })
}

fn signals_of_bluez<'m>(
    interface: &'static str,
    member: &'static str,
) -> zbus::Result<Builder<'m>> {
    MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(bluez::BLUEZ)?
        .interface(interface)?
        .member(member)
}

async fn next_signal(stream: &mut MessageStream) -> Option<zbus::Result<Message>> {
    use zbus::export::futures_core::Stream;

    future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}
