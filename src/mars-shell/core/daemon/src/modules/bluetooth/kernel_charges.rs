use std::collections::HashMap;
use std::future;
use std::io;
use std::path::PathBuf;

use mars_power_state::battery::{self, DeviceCharge};
use tokio::task::{self, JoinHandle};

use super::view::Dev;
use crate::util::system_root;
use crate::util::uevent::{Uevent, Uevents};

const POWER_SUPPLY_EVENT: &[u8] = b"SUBSYSTEM=power_supply";

type Charges = HashMap<String, DeviceCharge>;

pub(super) struct KernelCharges {
    power_supplies: PathBuf,
    latest: Charges,
    uevents: Option<Uevents>,
    reading: Option<JoinHandle<Charges>>,
    outdated: bool,
}

impl KernelCharges {
    pub(super) fn follow() -> KernelCharges {
        let uevents = Uevents::open()
            .inspect_err(|error| log::warn!("bluetooth: no battery events: {error}"))
            .ok();
        let relative = battery::POWER_SUPPLIES.trim_start_matches('/');
        let mut charges = KernelCharges {
            power_supplies: system_root().join(relative),
            latest: Charges::new(),
            uevents,
            reading: None,
            outdated: false,
        };
        charges.read_again();
        charges
    }

    pub(super) fn read_again(&mut self) {
        if self.reading.is_some() {
            self.outdated = true;
            return;
        }
        self.outdated = false;
        let power_supplies = self.power_supplies.clone();
        self.reading = Some(task::spawn_blocking(move || {
            battery::charges_by_address(&power_supplies)
        }));
    }

    pub(super) async fn changed(&mut self) {
        loop {
            tokio::select! {
                heard = device_battery_event(self.uevents.as_ref()) => {
                    if let Err(error) = heard {
                        log::warn!("bluetooth: battery events ended: {error}");
                        self.uevents = None;
                    }
                    self.read_again();
                }
                charges = finished(&mut self.reading) => {
                    self.reading = None;
                    if self.outdated {
                        self.read_again();
                    }
                    if charges != self.latest {
                        self.latest = charges;
                        return;
                    }
                }
            }
        }
    }

    pub(super) fn fill_in(&self, devices: &mut [Dev]) {
        for device in devices {
            let charge = self.latest.get(&device.address.to_uppercase()).copied();
            let by_cable = device.paired && charge.is_some_and(|charge| charge.by_cable);
            if (device.connected || by_cable) && device.battery.is_none() {
                device.battery = charge;
            }
        }
    }
}

async fn finished(reading: &mut Option<JoinHandle<Charges>>) -> Charges {
    match reading {
        Some(reading) => reading.await.unwrap_or_else(|error| {
            log::warn!("bluetooth: reading the kernel's batteries: {error}");
            Charges::new()
        }),
        None => future::pending().await,
    }
}

async fn device_battery_event(uevents: Option<&Uevents>) -> io::Result<()> {
    let Some(uevents) = uevents else {
        return future::pending().await;
    };
    loop {
        let heard = uevents.messages_carrying(POWER_SUPPLY_EVENT).await?;
        if heard.iter().any(may_be_a_devices) {
            return Ok(());
        }
    }
}

fn may_be_a_devices(event: &Uevent) -> bool {
    event.field("POWER_SUPPLY_SCOPE") == Some("Device") || event.field("ACTION") == Some("remove")
}
