use std::collections::HashMap;
use std::fs;
use std::path::Path;

use mars_ext::util::py;
use mars_ext::util::sysfs;

use super::{Battery, CHARGING, PERCENT};

const HID_ADDRESS: &str = "HID_UNIQ=";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceCharge {
    pub percent: i64,
    pub charging: bool,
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
            Some((hid_address(&folder)?, charge(&folder)?))
        })
        .collect()
}

fn hid_address(supply: &Path) -> Option<String> {
    let uevent = sysfs::text(&supply.join("device/uevent"))?;
    py::splitlines(&uevent)
        .into_iter()
        .find_map(|line| line.strip_prefix(HID_ADDRESS))
        .filter(|address| !address.is_empty())
        .map(str::to_uppercase)
}

fn charge(supply: &Path) -> Option<DeviceCharge> {
    let battery = Battery::read(supply)?;
    let percent = battery
        .number("capacity")
        .filter(|percent| (0..=PERCENT).contains(percent))?;
    Some(DeviceCharge {
        percent,
        charging: battery.status() == CHARGING,
    })
}
