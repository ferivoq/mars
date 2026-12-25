use super::Characteristics;
use super::le_bluetooth::Flag;
use super::le_bluetooth::LeBluetooth;
use crate::bluez::BluezError;

pub(super) struct LeSide {
    pub(super) object: String,
    pub(super) pending: bool,
}

pub(super) async fn bonded<G: LeBluetooth>(
    bluez: &G,
    device: &str,
    named: Characteristics,
) -> Result<Option<String>, BluezError> {
    if bluez.flag(device, Flag::LeBonded).await? {
        return Ok(Some(device.to_string()));
    }
    let address = bluez.address(device).await?;
    for advert in bluez.adverts_kept(device).await? {
        let is_of_device = (named.is_advert_of)(&advert.manufacturer_data, address);
        if is_of_device && bluez.flag(&advert.device, Flag::LeBonded).await? {
            return Ok(Some(advert.device));
        }
    }
    Ok(None)
}
