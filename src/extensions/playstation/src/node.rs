use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use super::look::Bus;

const DEVICES: &str = "sys/bus/hid/devices";
const USB_BUS: &str = "0003";
const BLUETOOTH_BUS: &str = "0005";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    pub path: PathBuf,
    pub bus: Bus,
}

#[must_use]
pub(super) fn of_controller(root: &Path, models: &[&str], address: &str) -> Option<Node> {
    let devices = match fs::read_dir(root.join(DEVICES)) {
        Ok(devices) => devices,
        Err(error) => {
            log::warn!("listing the input devices: {error}");
            return None;
        }
    };
    devices.flatten().find_map(|device| {
        let name = device.file_name().into_string().ok()?;
        let (bus, model) = name.split('.').next()?.split_once(':')?;
        let bus = match bus {
            USB_BUS => Bus::Usb,
            BLUETOOTH_BUS => Bus::Bluetooth,
            _ => return None,
        };
        let ours = models.contains(&model) && has_address(&device.path(), address).ok()?;
        ours.then_some(())?;
        let node = fs::read_dir(device.path().join("hidraw")).ok()?;
        let node = node.flatten().next()?.file_name();
        Some(Node {
            path: root.join("dev").join(node),
            bus,
        })
    })
}

fn has_address(device: &Path, address: &str) -> io::Result<bool> {
    let about = fs::read_to_string(device.join("uevent"))?;
    let unique = about
        .lines()
        .find_map(|line| line.strip_prefix("HID_UNIQ="));
    Ok(unique.is_some_and(|unique| unique.eq_ignore_ascii_case(address)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODELS: &[&str] = &["054C:0CE6", "054C:0DF2"];

    fn plugged(root: &Path, name: &str, address: &str, node: &str) {
        let device = root.join(DEVICES).join(name);
        fs::create_dir_all(device.join("hidraw").join(node)).unwrap();
        let about = format!("DRIVER=playstation\nHID_UNIQ={address}\n");
        fs::write(device.join("uevent"), about).unwrap();
    }

    #[test]
    fn the_node_is_the_one_whose_address_is_the_controllers_on_either_bus() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        plugged(root, "0005:054C:0CE6.0001", "aa:bb:cc:00:11:22", "hidraw4");
        plugged(root, "0003:054C:0DF2.0002", "aa:bb:cc:00:11:33", "hidraw7");
        plugged(root, "0003:046D:C548.0003", "aa:bb:cc:00:11:44", "hidraw1");
        let found = |address| of_controller(root, MODELS, address);
        let wireless = found("AA:BB:CC:00:11:22").unwrap();
        assert_eq!(wireless.bus, Bus::Bluetooth);
        assert!(wireless.path.ends_with("dev/hidraw4"));
        assert_eq!(found("AA:BB:CC:00:11:33").unwrap().bus, Bus::Usb);
        assert_eq!(found("AA:BB:CC:00:11:44"), None);
        assert_eq!(found("AA:BB:CC:00:11:55"), None);
    }
}
