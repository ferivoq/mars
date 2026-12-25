use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::view::DEVICE;
use crate::util::le_name::without_le_ending;
use crate::util::objmgr::Objects;
use crate::util::py;

const PUBLIC_ADDRESS: &str = "public";

#[derive(Default)]
pub(super) struct LeSides(BTreeMap<String, String>);

impl LeSides {
    pub(super) fn taken_out_of(objs: &mut Objects) -> LeSides {
        let sides: BTreeMap<String, String> = objs
            .iter()
            .filter_map(|(path, ifaces)| {
                let owner = owner_of(objs, ifaces.get(DEVICE)?)?;
                Some((path.clone(), owner))
            })
            .collect();
        objs.retain(|path, _| !sides.contains_key(path));
        LeSides(sides)
    }

    pub(super) fn of(&self, device: &str) -> Vec<String> {
        let sides = self.0.iter().filter(|(_, owner)| *owner == device);
        sides.map(|(side, _)| side.clone()).collect()
    }
}

fn owner_of(objs: &Objects, side: &Map<String, Value>) -> Option<String> {
    let sent = text(side, "Name")?;
    let name = without_le_ending(sent);
    if name == sent || !is_paired(side) || has_public_address(side) {
        return None;
    }
    let devices = objs
        .iter()
        .filter_map(|(path, ifaces)| Some((path, ifaces.get(DEVICE)?)));
    let mut owners = devices.filter(|(_, device)| {
        is_paired(device)
            && has_public_address(device)
            && device.get("Adapter") == side.get("Adapter")
            && text(device, "Name").map(without_le_ending) == Some(name)
    });
    owners.next().map(|(path, _)| path.clone())
}

fn text<'d>(device: &'d Map<String, Value>, property: &str) -> Option<&'d str> {
    device.get(property).and_then(Value::as_str)
}

fn is_paired(device: &Map<String, Value>) -> bool {
    py::truthy_opt(device.get("Paired")) || py::truthy_opt(device.get("Bonded"))
}

fn has_public_address(device: &Map<String, Value>) -> bool {
    text(device, "AddressType").is_none_or(|kind| kind == PUBLIC_ADDRESS)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::modules::bluetooth::products::tests::{device, objects};

    const HEADPHONES: &str = "/org/bluez/hci0/dev_classic";
    const LE_SIDE: &str = "/org/bluez/hci0/dev_le";

    fn both(classic: &Value, le: &Value) -> Objects {
        objects(&[
            ("dev_classic", device("AA:00:00:00:00:41", classic)),
            ("dev_le", device("C1:00:00:00:00:41", le)),
        ])
    }

    fn le_side() -> Value {
        json!({"Name": "Amp 41 [LE]", "Paired": true, "AddressType": "random"})
    }

    #[test]
    fn a_paired_le_side_with_its_own_address_is_no_device_of_its_own() {
        for classic_name in ["Amp 41", "Amp 41 [LE]"] {
            let classic = json!({"Name": classic_name, "Paired": true});
            let mut objs = both(&classic, &le_side());
            let sides = LeSides::taken_out_of(&mut objs);
            assert!(objs.contains_key(HEADPHONES) && !objs.contains_key(LE_SIDE));
            assert_eq!(sides.of(HEADPHONES), [LE_SIDE]);
        }
    }

    #[test]
    fn a_le_side_stays_listed_while_its_device_is_not_paired_here() {
        for classic in [
            json!({"Name": "Amp 41", "Paired": false}),
            json!({"Name": "Amp 40", "Paired": true}),
        ] {
            let mut objs = both(&classic, &le_side());
            let sides = LeSides::taken_out_of(&mut objs);
            assert!(objs.contains_key(LE_SIDE));
            assert!(sides.of(HEADPHONES).is_empty());
        }
    }

    #[test]
    fn only_a_paired_device_at_a_random_address_with_the_ending_is_a_le_side() {
        let classic = json!({"Name": "Amp 41", "Paired": true});
        for other in [
            json!({"Name": "Amp 41", "Paired": true, "AddressType": "random"}),
            json!({"Name": "Amp 41 [LE]", "Paired": true}),
            json!({"Name": "Amp 41 [LE]", "Paired": false, "AddressType": "random"}),
        ] {
            let mut objs = both(&classic, &other);
            LeSides::taken_out_of(&mut objs);
            assert!(objs.contains_key(LE_SIDE), "{other}");
        }
    }
}
