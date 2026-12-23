use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::machine::Machine;
use super::nvidia;
use super::pci_function::{self, Group, PciFunction};
use super::places::Places;
use crate::util::pci;
use crate::util::sysfs;
use mars_power_state::battery;

const POWER_SUPPLY: &str = "sys/class/power_supply";
const DRM: &str = "drm";
const CONNECTOR_STATUS: &str = "status";
const CONNECTED: &str = "connected";
const BUILT_IN_PANELS: [&str; 3] = ["-eDP-", "-LVDS-", "-DSI-"];
const RUNTIME_STATUS: &str = "power/runtime_status";
const SUSPENDED: &str = "suspended";

#[derive(Debug, Default)]
pub(super) struct Graphics {
    pub(super) has_battery: bool,
    pub(super) desktop_card: Option<String>,
    pub(super) asleep: HashSet<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Sleeper {
    status: PathBuf,
    was_asleep: bool,
}

impl Graphics {
    #[must_use]
    pub(super) fn read(places: &Places, machine: &Machine) -> Graphics {
        let has_battery = !battery::system_battery_folders(&places.system(POWER_SUPPLY)).is_empty();
        if !machine.is_hybrid() {
            return Graphics {
                has_battery,
                ..Graphics::default()
            };
        }
        let cards = || {
            machine
                .functions
                .iter()
                .filter(|function| function.group == Group::Graphics)
        };
        Graphics {
            has_battery,
            desktop_card: card_with_the_panel(places, cards()),
            asleep: cards()
                .filter(|function| is_asleep(&runtime_status(places, function)))
                .map(|function| function.address.clone())
                .collect(),
        }
    }

    #[must_use]
    pub(super) fn is_asleep(&self, device_id: &str) -> bool {
        self.asleep
            .iter()
            .any(|address| pci_function::id_of(address) == device_id)
    }

    #[must_use]
    pub(super) fn sleeper(&self, places: &Places, machine: &Machine) -> Option<Sleeper> {
        if !self.has_battery || !machine.is_hybrid() {
            return None;
        }
        let card = machine.functions.iter().find(|function| {
            nvidia::is_nvidia_graphics(function)
                && function.driver.as_deref() == Some(nvidia::MODULE)
        })?;
        Some(Sleeper {
            status: runtime_status(places, card),
            was_asleep: self.asleep.contains(&card.address),
        })
    }
}

impl Sleeper {
    #[must_use]
    pub(super) fn has_changed(&self) -> bool {
        is_asleep(&self.status) != self.was_asleep
    }
}

fn card_with_the_panel<'cards>(
    places: &Places,
    cards: impl Iterator<Item = &'cards PciFunction>,
) -> Option<String> {
    let mut with_panel = cards.filter(|card| drives_the_panel(&device_folder(places, card)));
    let first = with_panel.next()?;
    with_panel.next().is_none().then(|| first.address.clone())
}

fn drives_the_panel(device: &Path) -> bool {
    sysfs::sorted_entries(&device.join(DRM))
        .iter()
        .flat_map(|card| sysfs::sorted_entries(card))
        .filter(|connector| {
            let name = connector.file_name().unwrap_or_default().to_string_lossy();
            BUILT_IN_PANELS.iter().any(|panel| name.contains(panel))
        })
        .any(|connector| {
            sysfs::text(&connector.join(CONNECTOR_STATUS)).as_deref() == Some(CONNECTED)
        })
}

fn runtime_status(places: &Places, function: &PciFunction) -> PathBuf {
    device_folder(places, function).join(RUNTIME_STATUS)
}

fn device_folder(places: &Places, function: &PciFunction) -> PathBuf {
    places
        .system("/")
        .join(pci::FUNCTIONS)
        .join(&function.address)
}

fn is_asleep(status: &Path) -> bool {
    sysfs::text(status).as_deref() == Some(SUSPENDED)
}
