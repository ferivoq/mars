use std::collections::BTreeSet;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::StreamExt;
use zbus::Connection;
use zbus::MatchRule;
use zbus::Message;
use zbus::MessageStream;
use zbus::message::Type;
use zbus::zvariant::OwnedObjectPath;

use crate::bluez::Objects;
use crate::bluez::Properties;
use crate::bluez::managed;
use crate::bluez::text;
use crate::shared::DeviceSeen;
use crate::shared::Shared;

const TELEPHONY: &str = "org.pipewire.Telephony";
const TELEPHONY_PATH: &str = "/org/pipewire/Telephony";
const GATEWAY: &str = "org.pipewire.Telephony.AudioGateway1";
static NO_SESSION_TOLD: AtomicBool = AtomicBool::new(false);
const OPEN_AGAIN_AFTER: Duration = Duration::from_mins(1);

pub(crate) async fn watch(shared: Arc<Shared>) {
    loop {
        match follow(&shared).await {
            Ok(()) => log::debug!("the hands-free watch ended"),
            Err(error) => log::debug!("no hands-free watch: {error}"),
        }
        tokio::time::sleep(OPEN_AGAIN_AFTER).await;
    }
}

async fn follow(shared: &Shared) -> zbus::Result<()> {
    let session = Connection::session().await.inspect_err(|error| {
        if NO_SESSION_TOLD.swap(true, Ordering::Relaxed) {
            log::debug!("no session bus for the hands-free watch: {error}");
        } else {
            log::warn!("no session bus for the hands-free watch: {error}");
        }
    })?;
    let mut owners = stream(
        &session,
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(0, TELEPHONY)?
            .build(),
    )
    .await?;
    let mut added = stream(&session, manager_signal("InterfacesAdded")?).await?;
    let mut removed = stream(&session, manager_signal("InterfacesRemoved")?).await?;
    let mut gateways = HashMap::new();
    reload(&session, &mut gateways).await;
    publish(shared, &gateways);
    loop {
        tokio::select! {
            Some(_) = owners.next() => reload(&session, &mut gateways).await,
            Some(Ok(message)) = added.next() => gateway_added(&mut gateways, &message),
            Some(Ok(message)) = removed.next() => gateway_removed(&mut gateways, &message),
            else => return Ok(()),
        }
        publish(shared, &gateways);
    }
}

async fn stream(session: &Connection, rule: MatchRule<'_>) -> zbus::Result<MessageStream> {
    MessageStream::for_match_rule(rule, session, None).await
}

fn manager_signal(member: &'static str) -> zbus::Result<MatchRule<'static>> {
    Ok(MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(TELEPHONY)?
        .interface("org.freedesktop.DBus.ObjectManager")?
        .member(member)?
        .build())
}

async fn reload(session: &Connection, gateways: &mut HashMap<String, String>) {
    match managed(session, TELEPHONY, TELEPHONY_PATH).await {
        Ok(objects) => *gateways = gateways_of(&objects),
        Err(error) if is_gone(&error) => gateways.clear(),
        Err(error) => {
            log::warn!("the hands-free gateways couldn't be read, keeping the last: {error}");
        }
    }
}

fn is_gone(error: &zbus::Error) -> bool {
    matches!(
        error,
        zbus::Error::MethodError(name, _, _)
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
            )
    )
}

fn publish(shared: &Shared, gateways: &HashMap<String, String>) {
    let heard: BTreeSet<String> = gateways.values().cloned().collect();
    let mut hub = shared.hub();
    if hub.hands_free != heard {
        hub.hands_free = heard;
        drop(hub);
        shared.wake.notify_one();
    }
}

fn gateway_added(gateways: &mut HashMap<String, String>, message: &Message) {
    let Ok((path, interfaces)) = message
        .body()
        .deserialize::<(OwnedObjectPath, HashMap<String, Properties>)>()
    else {
        return;
    };
    if let Some(address) = interfaces.get(GATEWAY).and_then(address_of) {
        gateways.insert(path.to_string(), address);
    }
}

fn gateway_removed(gateways: &mut HashMap<String, String>, message: &Message) {
    let Ok((path, interfaces)) = message
        .body()
        .deserialize::<(OwnedObjectPath, Vec<String>)>()
    else {
        return;
    };
    if interfaces.iter().any(|name| name == GATEWAY) {
        gateways.remove(path.as_str());
    }
}

fn address_of(properties: &Properties) -> Option<String> {
    text(properties, "Address").map(|address| address.to_ascii_uppercase())
}

fn gateways_of(objects: &Objects) -> HashMap<String, String> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let address = address_of(interfaces.get(GATEWAY)?)?;
            Some((path.to_string(), address))
        })
        .collect()
}

pub(crate) fn refused(
    devices: &HashMap<String, DeviceSeen>,
    sounding: &BTreeSet<String>,
    hands_free: &BTreeSet<String>,
    allowed: impl Fn(&str) -> bool,
    device_of: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    let by_transport = sounding.iter().filter_map(|object| device_of(object));
    let by_hands_free = devices
        .iter()
        .filter(|(_, device)| hands_free.contains(&device.address.to_ascii_uppercase()))
        .map(|(path, _)| path.clone());
    let mut paths: Vec<String> = by_transport
        .chain(by_hands_free)
        .filter(|path| !allowed(path))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::OwnedValue;
    use zbus::zvariant::Value;

    use super::*;

    fn device(address: &str) -> DeviceSeen {
        DeviceSeen {
            address: address.to_owned(),
            ..DeviceSeen::default()
        }
    }

    fn rig() -> HashMap<String, DeviceSeen> {
        HashMap::from([
            ("/d/tab".to_owned(), device("40:DE:00:00:00:01")),
            ("/d/own".to_owned(), device("40:DE:00:00:00:02")),
            ("/d/idle".to_owned(), device("40:DE:00:00:00:03")),
        ])
    }

    fn only_tab_refused(path: &str) -> bool {
        path != "/d/tab"
    }

    fn under(object: &str) -> Option<String> {
        object.split("/sep").next().map(str::to_owned)
    }

    #[test]
    fn a_refused_device_with_a_hands_free_link_is_hushed() {
        let hands_free = BTreeSet::from(["40:DE:00:00:00:01".to_owned()]);
        let paths = refused(
            &rig(),
            &BTreeSet::new(),
            &hands_free,
            only_tab_refused,
            under,
        );
        assert_eq!(paths, ["/d/tab"]);
    }

    #[test]
    fn an_allowed_device_is_never_hushed() {
        let hands_free = BTreeSet::from(["40:DE:00:00:00:02".to_owned()]);
        let paths = refused(
            &rig(),
            &BTreeSet::new(),
            &hands_free,
            only_tab_refused,
            under,
        );
        assert!(paths.is_empty());
    }

    #[test]
    fn a_transport_and_a_hands_free_link_name_the_device_once() {
        let hands_free = BTreeSet::from(["40:DE:00:00:00:01".to_owned()]);
        let sounding = BTreeSet::from(["/d/tab/sep1/fd0".to_owned()]);
        let paths = refused(&rig(), &sounding, &hands_free, only_tab_refused, under);
        assert_eq!(paths, ["/d/tab"]);
    }

    #[test]
    fn a_gateway_names_its_phone_by_address() {
        let address = OwnedValue::try_from(Value::from("40:de:00:00:00:01")).expect("value");
        let objects = Objects::from([
            (
                OwnedObjectPath::try_from("/org/pipewire/Telephony/ag1").expect("path"),
                HashMap::from([(
                    GATEWAY.to_owned(),
                    Properties::from([("Address".to_owned(), address)]),
                )]),
            ),
            (
                OwnedObjectPath::try_from("/org/pipewire/Telephony/ag1/call1").expect("path"),
                HashMap::new(),
            ),
        ]);
        let gateways = gateways_of(&objects);
        assert_eq!(gateways.len(), 1);
        assert_eq!(gateways["/org/pipewire/Telephony/ag1"], "40:DE:00:00:00:01");
    }
}
