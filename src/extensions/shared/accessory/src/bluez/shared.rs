use zbus::Connection;
use zbus::fdo::DBusProxy;
use zbus::fdo::NameOwnerChangedStream;
use zbus::zvariant::OwnedValue;

use super::ANSWER_WITHIN;
use super::BLUEZ;
use super::BluezError;
use super::DEVICE;
use super::NAME_ARGUMENT;
use super::PROPERTIES;
use super::answered;

pub(crate) struct Watched {
    pub(crate) bus: Connection,
    pub(crate) names: DBusProxy<'static>,
    pub(crate) owners: NameOwnerChangedStream,
}

pub(crate) async fn watched() -> Result<Watched, BluezError> {
    let bus = Connection::system().await?;
    let names = answered(ANSWER_WITHIN, DBusProxy::new(&bus)).await?;
    let of_bluez = [(NAME_ARGUMENT, BLUEZ)];
    let owners = names.receive_name_owner_changed_with_args(&of_bluez);
    let owners = answered(ANSWER_WITHIN, owners).await?;
    Ok(Watched { bus, names, owners })
}

pub(crate) async fn property(
    bus: &Connection,
    path: &str,
    of: (&str, &str),
) -> Result<OwnedValue, BluezError> {
    let get = bus.call_method(Some(BLUEZ), path, Some(PROPERTIES), "Get", &of);
    let reply = answered(ANSWER_WITHIN, get).await?;
    let body = reply.body();
    Ok(body.deserialize::<OwnedValue>()?)
}

pub(crate) async fn uuids(bus: &Connection, device: &str) -> Result<Vec<String>, BluezError> {
    let uuids = property(bus, device, (DEVICE, "UUIDs")).await?;
    let uuids: Vec<String> = uuids.try_into().map_err(zbus::Error::from)?;
    Ok(uuids)
}
