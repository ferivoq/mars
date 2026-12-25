use std::collections::BTreeSet;
use std::mem;
use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time;

use super::Characteristics;
use super::le_bluetooth::Advert;
use super::le_bluetooth::Call;
use super::le_bluetooth::Flag;
use super::le_bluetooth::LeBluetooth;
use super::opening;
use crate::bluez::BluezError;

pub(super) const SET_UP_WITHIN: Duration = Duration::from_mins(1);
const DISCOVER_FOR: Duration = Duration::from_secs(15);
const BOND_WITHIN: Duration = Duration::from_secs(20);
const CONNECTS_PER_OBJECT: u32 = 2;

#[derive(Debug, Error)]
pub(super) enum SetUpError {
    #[error("{0}")]
    Bus(#[from] BluezError),
    #[error("the accessory was not found over Bluetooth LE within {} s", .0.as_secs())]
    NotFound(Duration),
    #[error("the accessory's LE bond was not there within {} s", .0.as_secs())]
    NotBonded(Duration),
    #[error("the accessory left before it was paired")]
    Left,
    #[error("the accessory was not set up within {} s", .0.as_secs())]
    TookTooLong(Duration),
}

#[derive(Default)]
pub(super) struct Progress {
    searching: bool,
    pub(super) le_side: Option<String>,
}

pub(super) async fn reached<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    named: Characteristics,
    progress: &mut Progress,
) -> Result<String, SetUpError> {
    let address = bluez.address(device).await?;
    let mut gone = BTreeSet::new();
    loop {
        let advertising = advertised(bluez, device, named, address, &gone);
        let le_side = searched(bluez, device, progress, advertising).await?;
        progress.le_side = Some(le_side.clone());
        let is_bonded = bluez.flag(&le_side, Flag::LeBonded).await?;
        if is_bonded || connected(bluez, device, &le_side).await {
            return Ok(le_side);
        }
        if let Err(error) = bluez.call(&le_side, letting_go_of(device, &le_side)).await {
            log::debug!("{device}: nothing to let go of at {le_side}: {error}");
        }
        progress.le_side = None;
        gone.insert(le_side);
    }
}

pub(super) async fn paired<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    le_side: &str,
) -> Result<bool, SetUpError> {
    let mut merged = bluez.changes(device).await?;
    let mut apart = bluez.changes(le_side).await?;
    let classic_was_up = bluez.flag(device, Flag::ClassicConnected).await?;
    if is_bonded(bluez, device, le_side).await? {
        return Ok(classic_was_up);
    }
    match bluez.call(le_side, Call::Pair).await {
        Ok(()) | Err(BluezError::Underway) => {}
        Err(error) => return Err(error.into()),
    }
    if !is_bonded(bluez, device, le_side).await? {
        let bonding = async {
            tokio::select! {
                bonded = opening::turned_on(&mut merged, Flag::LeBonded) => bonded,
                bonded = opening::turned_on(&mut apart, Flag::LeBonded) => bonded,
            }
        };
        let bonded = time::timeout(BOND_WITHIN, bonding).await;
        if !matches!(bonded, Ok(true)) {
            return Err(SetUpError::NotBonded(BOND_WITHIN));
        }
    }
    Ok(classic_was_up)
}

async fn is_bonded<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    le_side: &str,
) -> Result<bool, BluezError> {
    let merged = bluez.flag(device, Flag::LeBonded).await?;
    Ok(merged || bluez.flag(le_side, Flag::LeBonded).await?)
}

pub(super) async fn finished<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    le_side: &str,
    classic_was_up: bool,
) {
    if le_side == device {
        opening::prefer_classic(bluez, device).await;
    }
    if !classic_was_up {
        return;
    }
    let back = match bluez.flag(device, Flag::ClassicConnected).await {
        Ok(true) => return,
        Ok(false) => bluez.call(device, Call::ConnectClassic).await,
        Err(error) => Err(error),
    };
    if let Err(error) = back {
        log::warn!("{device}: connecting the accessory again after its set-up: {error}");
    }
}

pub(super) fn letting_go_of(device: &str, le_side: &str) -> Call {
    if le_side == device {
        Call::DisconnectLe
    } else {
        Call::Disconnect
    }
}

pub(super) async fn search_stopped<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    progress: &mut Progress,
) {
    if !mem::take(&mut progress.searching) {
        return;
    }
    if let Err(error) = bluez.stop_discovery().await {
        log::warn!("{device}: stopping the search for the accessory: {error}");
    }
}

async fn searched<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    progress: &mut Progress,
    advertised: impl Future<Output = Result<Option<String>, BluezError>>,
) -> Result<String, SetUpError> {
    progress.searching = true;
    let found = advertised.await;
    search_stopped(bluez, device, progress).await;
    found?.ok_or(SetUpError::NotFound(DISCOVER_FOR))
}

async fn advertised<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    named: Characteristics,
    address: [u8; 6],
    gone: &BTreeSet<String>,
) -> Result<Option<String>, BluezError> {
    let mut adverts = bluez.discover(device).await?;
    let matching = advert_of(&mut adverts, named, address, gone);
    Ok(time::timeout(DISCOVER_FOR, matching).await.ok().flatten())
}

async fn connected<G: LeBluetooth>(bluez: &G, device: &str, le_side: &str) -> bool {
    for _ in 0..CONNECTS_PER_OBJECT {
        match bluez.call(le_side, Call::Connect).await {
            Ok(()) | Err(BluezError::Underway) => return true,
            Err(error) => log::info!("{device}: not reached at {le_side}: {error}"),
        }
    }
    false
}

async fn advert_of(
    adverts: &mut UnboundedReceiver<Advert>,
    named: Characteristics,
    address: [u8; 6],
    gone: &BTreeSet<String>,
) -> Option<String> {
    while let Some(advert) = adverts.recv().await {
        let is_new = !gone.contains(&advert.device);
        if is_new && (named.is_advert_of)(&advert.manufacturer_data, address) {
            return Some(advert.device);
        }
    }
    None
}
