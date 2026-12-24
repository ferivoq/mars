use std::collections::HashMap;
use std::sync::PoisonError;

use mars_ext::util::send_if_listening;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use zbus::Message;
use zbus::MessageStream;
use zbus::zvariant::OwnedObjectPath;
use zbus::zvariant::Value;

use super::Interfaces;
use super::LeBluez;
use super::OBJECT_MANAGER;
use super::Properties;
use crate::bluez;
use crate::bluez::BluezError;
use crate::gatt::le_bluetooth::Advert;

pub(super) async fn start(
    le: &LeBluez,
    device: &str,
) -> Result<UnboundedReceiver<Advert>, BluezError> {
    let adapter = adapter_of(le, device).await?;
    let added = super::signals_of_bluez(OBJECT_MANAGER, "InterfacesAdded")?
        .path("/")?
        .build();
    let changed = super::signals_of_bluez(bluez::PROPERTIES, "PropertiesChanged")?
        .path_namespace(adapter.as_str())?
        .arg(0, bluez::DEVICE)?
        .build();
    let added = le.followed(added).await?;
    let changed = le.followed(changed).await?;
    let (adverts, receiver) = mpsc::unbounded_channel();
    tokio::spawn(forward(
        added,
        changed,
        under(adapter.as_str()),
        adverts.clone(),
    ));
    for advert in kept(le, adapter.as_str()).await? {
        send_if_listening(&adverts, advert);
    }
    scan(le, adapter.as_str()).await?;
    Ok(receiver)
}

pub(super) async fn adapter_of(le: &LeBluez, device: &str) -> Result<OwnedObjectPath, BluezError> {
    let adapter = bluez::property(&le.bus, device, (bluez::DEVICE, "Adapter")).await?;
    Ok(OwnedObjectPath::try_from(adapter).map_err(zbus::Error::from)?)
}

pub(super) async fn kept(le: &LeBluez, adapter: &str) -> Result<Vec<Advert>, BluezError> {
    let under = under(adapter);
    let managed = le.managed().await?.into_iter();
    let adverts = managed.filter_map(|(path, interfaces)| of_device(&path, interfaces, &under));
    Ok(adverts.collect())
}

fn under(adapter: &str) -> String {
    format!("{adapter}/")
}

async fn scan(le: &LeBluez, adapter: &str) -> Result<(), BluezError> {
    let filter = (bluez::ADAPTER, "SetDiscoveryFilter");
    let le_only = HashMap::from([("Transport", Value::from("le"))]);
    le.asked(bluez::ANSWER_WITHIN, adapter, filter, &le_only)
        .await?;
    let discovering = Some(adapter.to_owned());
    *le.discovering
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = discovering;
    let start = (bluez::ADAPTER, "StartDiscovery");
    le.asked(bluez::ANSWER_WITHIN, adapter, start, &()).await?;
    Ok(())
}

pub(super) async fn stop(le: &LeBluez) -> Result<(), BluezError> {
    let adapter = le
        .discovering
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let Some(adapter) = adapter else {
        return Ok(());
    };
    let stop = (bluez::ADAPTER, "StopDiscovery");
    le.asked(bluez::ANSWER_WITHIN, &adapter, stop, &()).await?;
    Ok(())
}

async fn forward(
    mut added: MessageStream,
    mut changed: MessageStream,
    under: String,
    adverts: UnboundedSender<Advert>,
) {
    loop {
        let heard = tokio::select! {
            signal = super::next_signal(&mut added) => {
                let Some(signal) = signal else { return };
                signal.map(|signal| of_added(&signal, &under))
            }
            signal = super::next_signal(&mut changed) => {
                let Some(signal) = signal else { return };
                signal.map(|signal| of_changed(&signal))
            }
            () = adverts.closed() => return,
        };
        match heard {
            Ok(Some(advert)) => send_if_listening(&adverts, advert),
            Ok(None) => {}
            Err(error) => log::warn!("discovering under {under}: {error}"),
        }
    }
}

fn of_added(signal: &Message, under: &str) -> Option<Advert> {
    let body = signal.body();
    let (path, interfaces) = body.deserialize::<(OwnedObjectPath, Interfaces)>().ok()?;
    of_device(&path, interfaces, under)
}

fn of_changed(signal: &Message) -> Option<Advert> {
    let header = signal.header();
    let path = header.path()?;
    let body = signal.body();
    let (_, properties, _) = body
        .deserialize::<(String, Properties, Vec<String>)>()
        .ok()?;
    advert(path.to_string(), properties)
}

fn of_device(path: &OwnedObjectPath, mut interfaces: Interfaces, under: &str) -> Option<Advert> {
    if !path.as_str().starts_with(under) {
        return None;
    }
    advert(path.to_string(), interfaces.remove(bluez::DEVICE)?)
}

fn advert(device: String, mut properties: Properties) -> Option<Advert> {
    let data = properties.remove("ManufacturerData")?;
    let data = HashMap::<u16, Vec<u8>>::try_from(data).ok()?;
    Some(Advert {
        device,
        manufacturer_data: data.into_iter().collect(),
    })
}
