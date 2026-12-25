use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time;
use tokio::time::Instant;

use super::Characteristics;
use super::Found;
use super::Held;
use super::Resolved;
use super::le_bluetooth::Call;
use super::le_bluetooth::Change;
use super::le_bluetooth::Flag;
use super::le_bluetooth::LeBluetooth;
use super::le_bluetooth::Listed;
use super::le_side;
use super::le_side::LeSide;
use super::reading;
use crate::bluez::BluezError;
use crate::transport::Unopened;

const OPEN_WITHIN: Duration = Duration::from_secs(30);
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5);
const EXPORTED_WITHIN: Duration = Duration::from_secs(10);
const SOUND_WITHIN: Duration = Duration::from_secs(6);
const SETTLED_AFTER: Duration = Duration::from_millis(500);

#[derive(Debug, Error)]
pub(super) enum OpenError {
    #[error("{0}")]
    Bus(#[from] BluezError),
    #[error("the accessory is not connected")]
    NotConnected,
    #[error("the accessory has no LE bond")]
    NotBonded,
    #[error("BlueZ stopped telling what changes on the accessory")]
    Unfollowed,
    #[error("the accessory's characteristics were not there within {} s", .0.as_secs())]
    Unresolved(Duration),
}

impl OpenError {
    #[must_use]
    pub(super) fn left_le_alone(&self) -> bool {
        matches!(self, OpenError::NotConnected | OpenError::NotBonded)
    }
}

impl From<OpenError> for Unopened {
    fn from(error: OpenError) -> Unopened {
        match error {
            OpenError::NotBonded => Unopened::NeedsSetup,
            OpenError::Bus(_)
            | OpenError::NotConnected
            | OpenError::Unfollowed
            | OpenError::Unresolved(_) => Unopened::Failed(error.to_string()),
        }
    }
}

pub(super) async fn open<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    named: Characteristics,
    le: &mut LeSide,
) -> Result<Resolved, OpenError> {
    if !bluez.flag(device, Flag::ClassicConnected).await? {
        return Err(OpenError::NotConnected);
    }
    let bonded = le_side::bonded(bluez, device, named).await?;
    le.object = bonded.ok_or(OpenError::NotBonded)?;
    let mut sounds = bluez.changes(device).await?;
    if le.object == device {
        prefer_classic(bluez, device).await;
    }
    if !bluez.flag(&le.object, Flag::LeConnected).await? {
        sound_had_its_turn(bluez, device, &mut sounds).await?;
        if !bluez.flag(device, Flag::ClassicConnected).await? {
            return Err(OpenError::NotConnected);
        }
    }
    let mut changes = bluez.changes(&le.object).await?;
    let deadline = Instant::now() + OPEN_WITHIN;
    let mut up_since = None;
    let exporting = exported(bluez, named, &mut changes, le, &mut up_since);
    let listed = match time::timeout_at(deadline, exporting).await {
        Ok(listed) => listed?,
        Err(_) => listed_at_the_deadline(bluez, &le.object, named, up_since).await?,
    };
    let held = held(bluez, device, named, listed).await;
    let reads = reading::begun(bluez.clone());
    Ok(Resolved {
        held,
        changes,
        reads,
    })
}

pub(super) async fn prefer_classic<G: LeBluetooth>(bluez: &G, device: &str) {
    let preferred = match bluez.prefers_classic(device).await {
        Ok(true) => return,
        Ok(false) => bluez.prefer_classic(device).await,
        Err(error) => Err(error),
    };
    if let Err(error) = preferred {
        log::warn!("{device}: keeping BlueZ from holding the LE link by itself: {error}");
    }
}

async fn sound_had_its_turn<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    changes: &mut UnboundedReceiver<Change>,
) -> Result<(), OpenError> {
    if bluez.has_sound(device).await? {
        return Ok(());
    }
    let sound_up = heard(changes, &Change::SoundUp);
    match time::timeout(SOUND_WITHIN, sound_up).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(OpenError::Unfollowed),
        Err(_) => {
            log::info!("{device}: no sound link came up, so LE is connected without one");
            Ok(())
        }
    }
}

pub(super) async fn turned_on(changes: &mut UnboundedReceiver<Change>, flag: Flag) -> bool {
    heard(changes, &Change::Flag { flag, on: true }).await
}

async fn heard(changes: &mut UnboundedReceiver<Change>, awaited: &Change) -> bool {
    while let Some(change) = changes.recv().await {
        if change == *awaited {
            return true;
        }
    }
    false
}

async fn exported<G: LeBluetooth>(
    bluez: &G,
    named: Characteristics,
    changes: &mut UnboundedReceiver<Change>,
    le: &mut LeSide,
    up_since: &mut Option<Instant>,
) -> Result<Vec<Listed>, OpenError> {
    loop {
        if !bluez.flag(&le.object, Flag::LeConnected).await? {
            *up_since = None;
            le.pending = true;
            match bluez.call(&le.object, Call::ConnectLe).await {
                Ok(()) | Err(BluezError::Underway) => {}
                Err(error) => {
                    le.pending = matches!(error, BluezError::Unanswered(_));
                    return Err(error.into());
                }
            }
            let le_up = turned_on(changes, Flag::LeConnected);
            if matches!(time::timeout(ASK_AGAIN_AFTER, le_up).await, Ok(false)) {
                return Err(OpenError::Unfollowed);
            }
            continue;
        }
        le.pending = false;
        up_since.get_or_insert_with(Instant::now);
        let listed = named_among(bluez.characteristics(&le.object).await?, named);
        let resolved = bluez.flag(&le.object, Flag::ServicesResolved).await?;
        if resolved && !listed.is_empty() && settled(changes).await {
            return Ok(listed);
        }
        if !resolved || listed.is_empty() {
            changes.recv().await.ok_or(OpenError::Unfollowed)?;
        }
        while changes.try_recv().is_ok() {}
    }
}

async fn settled(changes: &mut UnboundedReceiver<Change>) -> bool {
    let unsettling = async {
        while let Some(change) = changes.recv().await {
            if matches!(change, Change::Listed | Change::Flag { .. }) {
                return;
            }
        }
    };
    time::timeout(SETTLED_AFTER, unsettling).await.is_err()
}

async fn listed_at_the_deadline<G: LeBluetooth>(
    bluez: &G,
    le_object: &str,
    named: Characteristics,
    le_up_since: Option<Instant>,
) -> Result<Vec<Listed>, OpenError> {
    let had_time = le_up_since.is_some_and(|since| since.elapsed() >= EXPORTED_WITHIN);
    let le_up = bluez.flag(le_object, Flag::LeConnected).await?;
    if had_time && le_up && bluez.flag(le_object, Flag::ServicesResolved).await? {
        return Ok(named_among(bluez.characteristics(le_object).await?, named));
    }
    Err(OpenError::Unresolved(OPEN_WITHIN))
}

fn name_of(listed: &Listed, named: Characteristics) -> Option<&'static str> {
    let mut uuids = named.uuids.iter();
    let name = uuids.find(|uuid| uuid.eq_ignore_ascii_case(&listed.uuid));
    name.copied()
}

fn named_among(listed: Vec<Listed>, named: Characteristics) -> Vec<Listed> {
    let mut listed: Vec<Listed> = listed
        .into_iter()
        .filter(|listed| name_of(listed, named).is_some())
        .collect();
    listed.sort_by(|one, other| one.path.cmp(&other.path));
    listed
}

async fn held<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    named: Characteristics,
    listed: Vec<Listed>,
) -> Vec<Held> {
    let mut held: Vec<Held> = Vec::new();
    for listed in listed {
        let Some(characteristic) = name_of(&listed, named) else {
            continue;
        };
        let mut firsts = held.iter_mut();
        if let Some(first) = firsts.find(|held| held.found.characteristic == characteristic) {
            first.found.repeated = true;
            log::info!(
                "{device}: {characteristic} is there twice, and the one at {} is left alone",
                listed.path
            );
            continue;
        }
        let notifies = listed.has("notify") || listed.has("indicate");
        let found = Found {
            characteristic,
            read: listed.has("read"),
            write: listed.has("write"),
            notify: notifies && subscribed(bluez, device, &listed).await,
            repeated: false,
        };
        let path = listed.path;
        held.push(Held { found, path });
    }
    held
}

async fn subscribed<G: LeBluetooth>(bluez: &G, device: &str, listed: &Listed) -> bool {
    match bluez.subscribe(&listed.path).await {
        Ok(()) | Err(BluezError::Underway) => true,
        Err(error) => {
            log::warn!(
                "{device}: nothing will be heard of {} by itself: {error}",
                listed.uuid
            );
            false
        }
    }
}
