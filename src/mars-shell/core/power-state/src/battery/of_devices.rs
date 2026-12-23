use std::collections::HashMap;
use std::fs;
use std::path::Path;

use mars_ext::util::py;
use mars_ext::util::sysfs;

use super::{Battery, CHARGING, PERCENT};

const HID_ADDRESS: &str = "HID_UNIQ=";
const HID_OVER_USB: &str = "HID_ID=0003:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceCharge {
    pub percent: i64,
    pub charging: bool,
    pub by_cable: bool,
}

#[must_use]
pub fn charges_by_address(power_supplies: &Path) -> HashMap<String, DeviceCharge> {
    let Ok(supplies) = fs::read_dir(power_supplies) else {
        return HashMap::new();
    };
    supplies
        .flatten()
        .filter_map(|supply| {
            let folder = supply.path();
            let device = sysfs::text(&folder.join("device/uevent"))?;
            Some((hid_address(&device)?, charge(&folder, &device)?))
        })
        .collect()
}

fn hid_address(device: &str) -> Option<String> {
    py::splitlines(device)
        .into_iter()
        .find_map(|line| line.strip_prefix(HID_ADDRESS))
        .filter(|address| !address.is_empty())
        .map(str::to_uppercase)
}

fn charge(supply: &Path, device: &str) -> Option<DeviceCharge> {
    let battery = Battery::read(supply)?;
    let percent = battery
        .number("capacity")
        .filter(|percent| (0..=PERCENT).contains(percent))?;
    Some(DeviceCharge {
        percent,
        charging: battery.status() == CHARGING,
        by_cable: py::splitlines(device)
            .into_iter()
            .any(|line| line.starts_with(HID_OVER_USB)),
    })
}
