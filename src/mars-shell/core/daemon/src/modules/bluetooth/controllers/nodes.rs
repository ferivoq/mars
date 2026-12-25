use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

pub(super) const FOLDER: &str = "dev";
const DEVICES: &str = "sys/bus/hid/devices";
const DRIVER: &str = "DRIVER=playstation";
const ADDRESS: &str = "HID_UNIQ=";

pub(super) type Nodes = BTreeMap<String, PathBuf>;

#[must_use]
pub(super) fn of_controllers(root: &Path) -> Nodes {
    let devices = match fs::read_dir(root.join(DEVICES)) {
        Ok(devices) => devices,
        Err(error) => {
            log::debug!("listing the input devices: {error}");
            return Nodes::new();
        }
    };
    devices
        .flatten()
        .filter_map(|device| {
            let device = device.path();
            let address = address_of(&fs::read_to_string(device.join("uevent")).ok()?)?;
            let node = fs::read_dir(device.join("hidraw")).ok()?.flatten().next()?;
            Some((address, root.join(FOLDER).join(node.file_name())))
        })
        .collect()
}

fn address_of(uevent: &str) -> Option<String> {
    uevent.lines().find(|line| *line == DRIVER)?;
    let address = uevent.lines().find_map(|line| line.strip_prefix(ADDRESS))?;
    (!address.is_empty()).then(|| address.to_uppercase())
}
