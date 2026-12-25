#![expect(
    clippy::unused_self,
    reason = "zbus serves an interface's methods and properties through &self"
)]

use std::time::Duration;

use tokio::sync::mpsc;
use zbus::Connection;
use zbus::message::Header;
use zbus::zvariant::{ObjectPath, OwnedObjectPath};

use super::super::bluetoothd::sent_by_bluetoothd;
use super::super::products::PAIRING_FRAMES;
use super::super::view::BLUEZ;
use crate::util::bus_call::{self, CallError, Target};

pub(super) const APP_ROOT: &str = "/com/marslinux/shell/bluetooth_nearby";
pub(super) const MONITOR_PATH: &str = "/com/marslinux/shell/bluetooth_nearby/pairing_adverts";
pub(super) const MANAGER: &str = "org.bluez.AdvertisementMonitorManager1";
const REGISTER_WITHIN: Duration = Duration::from_secs(10);
const OR_PATTERNS: &str = "or_patterns";
const FROM_THE_FIRST_BYTE: u8 = 0;
const SERVICE_DATA_16_BIT_UUID: u8 = 0x16;
const MANUFACTURER_DATA: u8 = 0xff;
const FAST_PAIR_UUID_LITTLE_ENDIAN: [u8; 2] = [0x2c, 0xfe];
pub(super) const CLOSE_DBM: i16 = -60;
const GONE_DBM: i16 = -85;
const CLOSE_FOR_SECONDS: u16 = 1;
pub(super) const FOUND_DUE_WITHIN: Duration = Duration::from_secs(5);
const GONE_FOR_SECONDS: u16 = 6;
const SAMPLE_EVERY_TENTHS_OF_A_SECOND: u16 = 5;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Sighting {
    Close(String),
    Gone(String),
}

pub(super) struct Monitor {
    pub sightings: mpsc::UnboundedSender<Sighting>,
    pub conn: Connection,
}

impl Monitor {
    async fn tell(&self, header: &Header<'_>, sighting: Sighting) -> zbus::fdo::Result<()> {
        if !sent_by_bluetoothd(&self.conn, header).await {
            return Err(zbus::fdo::Error::AccessDenied("not bluetoothd".into()));
        }
        if self.sightings.send(sighting).is_err() {
            log::debug!("bluetooth-nearby: a sighting came while the module restarts");
        }
        Ok(())
    }
}

#[zbus::interface(name = "org.bluez.AdvertisementMonitor1")]
impl Monitor {
    fn release(&self) {}

    fn activate(&self) {}

    async fn device_found(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
    ) -> zbus::fdo::Result<()> {
        self.tell(&header, Sighting::Close(device.to_string()))
            .await
    }

    async fn device_lost(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
    ) -> zbus::fdo::Result<()> {
        self.tell(&header, Sighting::Gone(device.to_string())).await
    }

    #[zbus(property, name = "Type")]
    fn monitor_type(&self) -> &str {
        OR_PATTERNS
    }

    #[zbus(property, name = "RSSIHighThreshold")]
    fn close_dbm(&self) -> i16 {
        CLOSE_DBM
    }

    #[zbus(property, name = "RSSIHighTimeout")]
    fn close_for(&self) -> u16 {
        CLOSE_FOR_SECONDS
    }

    #[zbus(property, name = "RSSILowThreshold")]
    fn gone_dbm(&self) -> i16 {
        GONE_DBM
    }

    #[zbus(property, name = "RSSILowTimeout")]
    fn gone_for(&self) -> u16 {
        GONE_FOR_SECONDS
    }

    #[zbus(property, name = "RSSISamplingPeriod")]
    fn sample_every(&self) -> u16 {
        SAMPLE_EVERY_TENTHS_OF_A_SECOND
    }

    #[zbus(property)]
    fn patterns(&self) -> Vec<(u8, u8, Vec<u8>)> {
        let fast_pair = (
            FROM_THE_FIRST_BYTE,
            SERVICE_DATA_16_BIT_UUID,
            FAST_PAIR_UUID_LITTLE_ENDIAN.to_vec(),
        );
        let pairing_frames = PAIRING_FRAMES.iter().map(|frame| {
            let company_then_frame =
                [frame.company.to_le_bytes().as_slice(), frame.starts_with].concat();
            (FROM_THE_FIRST_BYTE, MANUFACTURER_DATA, company_then_frame)
        });
        [fast_pair].into_iter().chain(pairing_frames).collect()
    }
}

pub(super) async fn register(conn: &Connection, adapter: &str) -> Result<(), CallError> {
    tell_manager(conn, adapter, "RegisterMonitor").await
}

pub(super) async fn unregister(conn: &Connection, adapter: &str) -> Result<(), CallError> {
    tell_manager(conn, adapter, "UnregisterMonitor").await
}

async fn tell_manager(conn: &Connection, adapter: &str, method: &str) -> Result<(), CallError> {
    let target = Target {
        service: BLUEZ,
        path: adapter,
        interface: MANAGER,
    };
    let app = ObjectPath::from_static_str_unchecked(APP_ROOT);
    bus_call::call(conn, &target, method, &(app,), REGISTER_WITHIN).await
}
