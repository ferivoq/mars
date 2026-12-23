use std::collections::HashSet;
use std::fs;
use std::path::Path;

use mars_hardware_ids::PciId;

use super::devices::Kind;
use super::makers;
use super::pci_function;
use super::places::Places;
use crate::modules::about::hardware;
use crate::util::pci;
use crate::util::sysfs;
use crate::util::usb::{self, Plugged};

const USB_NAMES: &str = "/usr/share/hwdata/usb.ids";
const PRODUCT_NAME: &str = "product";
const INTERFACE_FILES: [&str; 3] = [
    "bInterfaceClass",
    "bInterfaceSubClass",
    "bInterfaceProtocol",
];
const BLUETOOTH_INTERFACE: [&str; 3] = ["e0", "01", "01"];
const CAMERA_INTERFACE: [&str; 2] = ["0e", "01"];
const BLUETOOTH_CLASS: u32 = 0x0d11;
const CAMERA_CLASS: u32 = 0x0480;
const CAMERA_CHIP: &str = "ipu";
const USB_PREFIX: &str = "usb:";

#[derive(Clone, Debug)]
pub(super) struct ListedOnly {
    pub(super) id: String,
    pub(super) kind: Kind,
    pub(super) name: String,
    pub(super) module: Option<String>,
}

#[must_use]
pub(super) fn read(places: &Places) -> Vec<ListedOnly> {
    let root = places.system("/");
    let usb_names = fs::read_to_string(places.system(USB_NAMES)).unwrap_or_default();
    let mut found: Vec<ListedOnly> = usb::plugged_in(&root)
        .iter()
        .filter_map(|plugged| usb_device(plugged, &usb_names))
        .collect();
    found.extend(pci_devices(places, &root));
    let mut seen = HashSet::new();
    found.retain(|device| seen.insert(device.id.clone()));
    found
}

fn usb_device(plugged: &Plugged, usb_names: &str) -> Option<ListedOnly> {
    let (kind, module) = plugged.interfaces().into_iter().find_map(|interface| {
        let class = INTERFACE_FILES.map(|file| sysfs::text(&interface.join(file)));
        let class: Vec<&str> = class
            .iter()
            .map(|part| part.as_deref().unwrap_or(""))
            .collect();
        let kind = if class == BLUETOOTH_INTERFACE {
            Kind::Bluetooth
        } else if class.starts_with(&CAMERA_INTERFACE) {
            Kind::Camera
        } else {
            return None;
        };
        Some((kind, sysfs::bound_driver(&interface)))
    })?;
    Some(ListedOnly {
        id: format!("{USB_PREFIX}{}", plugged.usb),
        name: usb_name(plugged, kind, usb_names),
        kind,
        module,
    })
}

fn usb_name(plugged: &Plugged, kind: Kind, usb_names: &str) -> String {
    let vendor = plugged.usb.vendor;
    let own = sysfs::text(&plugged.folder.join(PRODUCT_NAME)).filter(|name| !name.is_empty());
    let catalogued = PciId {
        vendor,
        device: plugged.usb.product,
    }
    .name_in(usb_names);
    let name = if kind == Kind::Bluetooth {
        catalogued.or(own)
    } else {
        own.or(catalogued)
    };
    makers::with_maker(vendor, &name.unwrap_or_else(|| kind.heading().to_string()))
}

fn pci_devices(places: &Places, root: &Path) -> Vec<ListedOnly> {
    let wanted: Vec<_> = sysfs::sorted_entries(&root.join(pci::FUNCTIONS))
        .into_iter()
        .filter_map(|folder| Some((pci_kind(&folder)?, folder)))
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let names = fs::read_to_string(places.system(pci::NAMES)).unwrap_or_default();
    wanted
        .into_iter()
        .filter_map(|(kind, folder)| {
            let id = pci::id_of(&folder)?;
            let name = id
                .name_in(&names)
                .unwrap_or_else(|| kind.heading().to_string());
            Some(ListedOnly {
                id: pci_function::id_of(folder.file_name()?.to_str()?),
                kind,
                name: makers::with_maker(id.vendor, hardware::marketing_name(&name)),
                module: sysfs::bound_driver(&folder),
            })
        })
        .collect()
}

fn pci_kind(folder: &Path) -> Option<Kind> {
    match pci::class_code(folder)? >> 8 {
        BLUETOOTH_CLASS => Some(Kind::Bluetooth),
        CAMERA_CLASS => sysfs::bound_driver(folder)?
            .contains(CAMERA_CHIP)
            .then_some(Kind::Camera),
        _ => None,
    }
}
