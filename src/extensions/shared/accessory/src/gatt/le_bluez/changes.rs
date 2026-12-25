use mars_ext::util::send_if_listening;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use zbus::Message;
use zbus::MessageStream;
use zbus::zvariant::OwnedObjectPath;

use super::CHARACTERISTIC;
use super::Interfaces;
use super::LE_LINK;
use super::LeBluez;
use super::OBJECT_MANAGER;
use super::Properties;
use super::SOUND;
use crate::bluez;
use crate::bluez::BluezError;
use crate::gatt::le_bluetooth::Change;
use crate::gatt::le_bluetooth::Flag;

const FLAGS: [Flag; 4] = [
    Flag::ClassicConnected,
    Flag::LeConnected,
    Flag::LeBonded,
    Flag::ServicesResolved,
];

pub(super) async fn follow(
    le: &LeBluez,
    device: &str,
) -> Result<UnboundedReceiver<Change>, BluezError> {
    let changed = super::signals_of_bluez(bluez::PROPERTIES, "PropertiesChanged")?
        .path_namespace(device)?
        .build();
    let added = super::signals_of_bluez(OBJECT_MANAGER, "InterfacesAdded")?
        .path("/")?
        .build();
    let changed = le.followed(changed).await?;
    let added = le.followed(added).await?;
    let (changes, receiver) = mpsc::unbounded_channel();
    tokio::spawn(forward(changed, added, device.to_owned(), changes));
    Ok(receiver)
}

async fn forward(
    mut changed: MessageStream,
    mut added: MessageStream,
    device: String,
    changes: UnboundedSender<Change>,
) {
    loop {
        let heard = tokio::select! {
            signal = super::next_signal(&mut changed) => {
                let Some(signal) = signal else { return };
                signal.map(|signal| of_changed(&signal, &device))
            }
            signal = super::next_signal(&mut added) => {
                let Some(signal) = signal else { return };
                signal.map(|signal| of_added(&signal, &device))
            }
            () = changes.closed() => return,
        };
        match heard {
            Ok(heard) => {
                for change in heard {
                    send_if_listening(&changes, change);
                }
            }
            Err(error) => log::warn!("following {device}: {error}"),
        }
    }
}

fn of_changed(signal: &Message, device: &str) -> Vec<Change> {
    let header = signal.header();
    let Some(path) = header.path() else {
        return Vec::new();
    };
    let body = signal.body();
    let Ok((interface, mut properties, _)) =
        body.deserialize::<(String, Properties, Vec<String>)>()
    else {
        return Vec::new();
    };
    if path.as_str() == device {
        return flags(&interface, &mut properties);
    }
    if interface != CHARACTERISTIC {
        return Vec::new();
    }
    let value = properties.remove("Value");
    let value = value.and_then(|value| Vec::<u8>::try_from(value).ok());
    let change = value.map(|value| Change::Value {
        characteristic: path.to_string(),
        value,
    });
    change.into_iter().collect()
}

fn of_added(signal: &Message, device: &str) -> Vec<Change> {
    let body = signal.body();
    let Ok((path, mut interfaces)) = body.deserialize::<(OwnedObjectPath, Interfaces)>() else {
        return Vec::new();
    };
    if path.as_str() != device {
        let under_the_device = path
            .as_str()
            .strip_prefix(device)
            .is_some_and(|rest| rest.starts_with('/'));
        if !under_the_device {
            return Vec::new();
        }
        let listed = interfaces.contains_key(CHARACTERISTIC);
        let sound_up = interfaces.contains_key(SOUND);
        let changes = [
            listed.then_some(Change::Listed),
            sound_up.then_some(Change::SoundUp),
        ];
        return changes.into_iter().flatten().collect();
    }
    let le = interfaces.remove(LE_LINK);
    le.map_or_else(Vec::new, |mut properties| flags(LE_LINK, &mut properties))
}

fn flags(interface: &str, properties: &mut Properties) -> Vec<Change> {
    let mut changes = Vec::new();
    for flag in FLAGS {
        let (of, name) = super::property_of(flag);
        if of != interface {
            continue;
        }
        let on = properties.remove(name);
        if let Some(on) = on.and_then(|on| bool::try_from(on).ok()) {
            changes.push(Change::Flag { flag, on });
        }
    }
    changes
}
