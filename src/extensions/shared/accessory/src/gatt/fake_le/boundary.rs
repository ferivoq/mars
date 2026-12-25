use mars_ext::util::send_if_listening;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time;

use super::FakeLe;
use super::state::Quirk;
use super::state::failure;
use crate::bluez;
use crate::bluez::BluezError;
use crate::gatt::le_bluetooth::Advert;
use crate::gatt::le_bluetooth::Call;
use crate::gatt::le_bluetooth::Change;
use crate::gatt::le_bluetooth::Flag;
use crate::gatt::le_bluetooth::LeBluetooth;
use crate::gatt::le_bluetooth::Listed;

impl FakeLe {
    async fn disconnect_le(&self, device: &str) -> Result<(), BluezError> {
        let takes = {
            let mut state = self.state();
            state.note("Disconnect LE");
            state.disconnect_takes
        };
        if let Some(takes) = takes {
            time::sleep(takes).await;
        }
        self.state().called(device, Call::DisconnectLe)
    }

    async fn unless_silent(&self, characteristic: &str) -> Result<(), BluezError> {
        let is_silent = {
            let mut state = self.state();
            let uuid = state.at(characteristic)?.uuid.clone();
            state.silent.contains(&uuid)
        };
        if is_silent {
            time::sleep(bluez::ANSWER_WITHIN).await;
            return Err(BluezError::Unanswered(bluez::ANSWER_WITHIN));
        }
        Ok(())
    }
}

impl LeBluetooth for FakeLe {
    async fn uuids(&self, _device: &str) -> Result<Vec<String>, BluezError> {
        Ok(Vec::new())
    }

    async fn address(&self, _device: &str) -> Result<[u8; 6], BluezError> {
        Ok(FakeLe::ADDRESS)
    }

    async fn flag(&self, device: &str, flag: Flag) -> Result<bool, BluezError> {
        Ok(self.state().is_on(device, flag))
    }

    async fn has_sound(&self, _device: &str) -> Result<bool, BluezError> {
        Ok(!self.state().quirks.contains(&Quirk::SoundStaysDown))
    }

    async fn prefers_classic(&self, _device: &str) -> Result<bool, BluezError> {
        Ok(self.state().prefers_classic)
    }

    async fn prefer_classic(&self, _device: &str) -> Result<(), BluezError> {
        let mut state = self.state();
        state.note("PreferredBearer bredr");
        state.prefers_classic = true;
        Ok(())
    }

    async fn call(&self, device: &str, call: Call) -> Result<(), BluezError> {
        if call == Call::DisconnectLe {
            return self.disconnect_le(device).await;
        }
        self.state().called(device, call)
    }

    async fn changes(&self, device: &str) -> Result<UnboundedReceiver<Change>, BluezError> {
        let (to, changes) = mpsc::unbounded_channel();
        self.state().changes.push((device.to_string(), to));
        Ok(changes)
    }

    async fn characteristics(&self, device: &str) -> Result<Vec<Listed>, BluezError> {
        let state = self.state();
        if !state.has_le_at(device) {
            return Ok(Vec::new());
        }
        let exported = state.exported.unwrap_or(state.characteristics.len());
        let listed = state.characteristics.iter().take(exported);
        let listed = listed.map(|held| Listed {
            path: format!("{device}{}", held.suffix),
            uuid: held.uuid.clone(),
            flags: held.flags.clone(),
        });
        Ok(listed.collect())
    }

    async fn subscribe(&self, characteristic: &str) -> Result<(), BluezError> {
        let mut state = self.state();
        let uuid = state.at(characteristic)?.uuid.clone();
        state.note(&format!("StartNotify {uuid}"));
        if state.notifies_failed.contains(&uuid) {
            return Err(failure("org.bluez.Error.NotSupported"));
        }
        Ok(())
    }

    async fn read(&self, characteristic: &str) -> Result<Vec<u8>, BluezError> {
        let (is_failing, value) = {
            let mut state = self.state();
            let held = state.at(characteristic)?;
            let (uuid, value) = (held.uuid.clone(), held.value.clone());
            state.note(&format!("ReadValue {uuid}"));
            (state.reads_failed.contains(&uuid), value)
        };
        self.unless_silent(characteristic).await?;
        if is_failing {
            return Err(failure("org.bluez.Error.Failed: ATT error 0x0e"));
        }
        Ok(value)
    }

    async fn write(&self, characteristic: &str, value: &[u8]) -> Result<(), BluezError> {
        {
            let mut state = self.state();
            let uuid = state.at(characteristic)?.uuid.clone();
            state.note(&format!("WriteValue {uuid} {value:?}"));
            if state.writes_refused.contains(&uuid) {
                return Err(failure("org.bluez.Error.Failed: ATT error 0x80"));
            }
            state.at(characteristic)?.value = value.to_vec();
            state.written.push((uuid, value.to_vec()));
        }
        self.unless_silent(characteristic).await
    }

    async fn adverts_kept(&self, _device: &str) -> Result<Vec<Advert>, BluezError> {
        Ok(self.state().adverts.clone())
    }

    async fn discover(&self, _device: &str) -> Result<UnboundedReceiver<Advert>, BluezError> {
        let mut state = self.state();
        state.note("StartDiscovery");
        if state.quirks.contains(&Quirk::DiscoveryFails) {
            return Err(failure("org.bluez.Error.NotReady"));
        }
        let (to, adverts) = mpsc::unbounded_channel();
        for advert in &state.adverts {
            send_if_listening(&to, advert.clone());
        }
        state.searches.push(to);
        state.discovering = true;
        Ok(adverts)
    }

    async fn stop_discovery(&self) -> Result<(), BluezError> {
        let mut state = self.state();
        state.note("StopDiscovery");
        state.searches.clear();
        state.discovering = false;
        Ok(())
    }
}
