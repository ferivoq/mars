mod boundary;
mod state;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::time::Duration;

use mars_ext::util::send_if_listening;

use super::le_bluetooth::Advert;
use super::le_bluetooth::Change;
use super::le_bluetooth::Flag;
use state::Characteristic;
use state::Quirk;
use state::State;

#[derive(Clone)]
pub struct FakeLe {
    state: Arc<Mutex<State>>,
}

impl FakeLe {
    pub const ADDRESS: [u8; 6] = [0x5a, 0, 0, 0, 0, 0x01];

    #[must_use]
    pub fn bonded() -> FakeLe {
        let fake = FakeLe::unbonded();
        fake.state().set(Flag::LeBonded, true);
        fake
    }

    #[must_use]
    pub fn unbonded() -> FakeLe {
        let mut state = State::default();
        state.set(Flag::ClassicConnected, true);
        FakeLe {
            state: Arc::new(Mutex::new(state)),
        }
    }

    #[must_use]
    pub fn with_characteristic(self, uuid: &str, flags_words: &str, value: &[u8]) -> FakeLe {
        let number = self.state().characteristics.len() + 1;
        let suffix = format!("/service0001/char{number:04}");
        self.with_characteristic_at(&suffix, uuid, flags_words, value)
    }

    #[must_use]
    pub fn with_characteristic_at(
        self,
        path_suffix: &str,
        uuid: &str,
        flags_words: &str,
        value: &[u8],
    ) -> FakeLe {
        let flags = flags_words.split_whitespace().map(str::to_string);
        let characteristic = Characteristic {
            suffix: path_suffix.to_string(),
            uuid: uuid.to_string(),
            flags: flags.collect(),
            value: value.to_vec(),
        };
        self.state().characteristics.push(characteristic);
        self
    }

    #[must_use]
    pub fn with_le_side_apart_at(self, object_path: &str) -> FakeLe {
        self.state().apart = Some(object_path.to_string());
        self
    }

    #[must_use]
    pub fn refusing_writes_to(self, uuid: &str) -> FakeLe {
        self.state().writes_refused.push(uuid.to_string());
        self
    }

    #[must_use]
    pub fn failing_reads_of(self, uuid: &str) -> FakeLe {
        self.state().reads_failed.push(uuid.to_string());
        self
    }

    #[must_use]
    pub fn unreachable_at(self, object_path: &str) -> FakeLe {
        self.state().unreachable.push(object_path.to_string());
        self
    }

    #[must_use]
    pub fn preferring_classic(self) -> FakeLe {
        self.state().prefers_classic = true;
        self
    }

    #[must_use]
    pub fn with_le_up(self) -> FakeLe {
        self.state().set(Flag::LeConnected, true);
        self.state().set(Flag::ServicesResolved, true);
        self
    }

    #[must_use]
    pub fn with_classic_down(self) -> FakeLe {
        self.state().set(Flag::ClassicConnected, false);
        self
    }

    #[must_use]
    pub fn resolved_by_classic(self) -> FakeLe {
        self.state().set(Flag::ServicesResolved, true);
        self
    }

    #[must_use]
    pub fn withholding_characteristics(self) -> FakeLe {
        self.state().exported = Some(0);
        self
    }

    #[must_use]
    pub fn failing_notify_of(self, uuid: &str) -> FakeLe {
        self.state().notifies_failed.push(uuid.to_string());
        self
    }

    #[must_use]
    pub fn flaky_at(self, object_path: &str) -> FakeLe {
        self.state().flaky.push(object_path.to_string());
        self
    }

    #[must_use]
    pub fn disconnecting_le_in(self, takes: Duration) -> FakeLe {
        self.state().disconnect_takes = Some(takes);
        self
    }

    #[must_use]
    pub fn bonding_late(self) -> FakeLe {
        self.with_quirk(Quirk::BondsLate)
    }

    #[must_use]
    pub fn holding_le_down(self) -> FakeLe {
        self.with_quirk(Quirk::LeStaysDown)
    }

    #[must_use]
    pub fn never_resolving(self) -> FakeLe {
        self.with_quirk(Quirk::ResolvesNever)
    }

    #[must_use]
    pub fn connecting_le_underway(self) -> FakeLe {
        self.with_quirk(Quirk::ConnectsUnderway)
    }

    #[must_use]
    pub fn failing_pair(self) -> FakeLe {
        self.with_quirk(Quirk::PairFails)
    }

    #[must_use]
    pub fn dropping_classic_on_pair(self) -> FakeLe {
        self.with_quirk(Quirk::ClassicDropsOnPair)
    }

    #[must_use]
    pub fn failing_discovery(self) -> FakeLe {
        self.with_quirk(Quirk::DiscoveryFails)
    }

    #[must_use]
    pub fn without_sound(self) -> FakeLe {
        self.with_quirk(Quirk::SoundStaysDown)
    }

    pub fn start_sound(&self) {
        let mut state = self.state();
        state.quirks.retain(|quirk| *quirk != Quirk::SoundStaysDown);
        state.tell(None, &Change::SoundUp);
    }

    pub fn fall_silent_on(&self, uuid: &str) {
        self.state().silent.push(uuid.to_string());
    }

    pub fn refuse_le(&self) {
        self.state().quirks.push(Quirk::LeRefused);
    }

    pub fn release_le(&self) {
        let mut state = self.state();
        state.quirks.retain(|quirk| *quirk != Quirk::LeStaysDown);
        state.bring_le_up();
    }

    pub fn bond(&self) {
        self.state().turn(Flag::LeBonded, true);
    }

    pub fn lose_classic(&self) {
        self.state().turn(Flag::ClassicConnected, false);
    }

    pub fn export(&self, device_path: &str, count: usize) {
        let mut state = self.state();
        let exported = state.exported.unwrap_or_default() + count;
        state.exported = Some(exported);
        state.tell(Some(device_path), &Change::Listed);
    }

    pub fn resolve_services(&self) {
        self.state().turn(Flag::ServicesResolved, true);
    }

    pub fn notify(&self, device_path: &str, uuid: &str, value: &[u8]) {
        let mut state = self.state();
        let held = state.characteristics.iter_mut();
        let first = held
            .filter(|held| held.uuid == uuid)
            .min_by(|one, other| one.suffix.cmp(&other.suffix))
            .expect("the characteristic notified is on the device");
        first.value = value.to_vec();
        let change = Change::Value {
            characteristic: format!("{device_path}{}", first.suffix),
            value: value.to_vec(),
        };
        state.tell(Some(device_path), &change);
    }

    pub fn lose_le(&self, device_path: &str) {
        let mut state = self.state();
        state.set(Flag::LeConnected, false);
        state.set(Flag::ServicesResolved, false);
        let lost = Change::Flag {
            flag: Flag::LeConnected,
            on: false,
        };
        state.tell(Some(device_path), &lost);
    }

    pub fn advertise(&self, object_path: &str, manufacturer_data: BTreeMap<u16, Vec<u8>>) {
        let advert = Advert {
            device: object_path.to_string(),
            manufacturer_data,
        };
        let mut state = self.state();
        for search in &state.searches {
            send_if_listening(search, advert.clone());
        }
        state.adverts.push(advert);
    }

    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    #[must_use]
    pub fn written(&self) -> Vec<(String, Vec<u8>)> {
        self.state().written.clone()
    }

    #[must_use]
    pub fn is_discovering(&self) -> bool {
        self.state().discovering
    }

    fn with_quirk(self, quirk: Quirk) -> FakeLe {
        self.state().quirks.push(quirk);
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
