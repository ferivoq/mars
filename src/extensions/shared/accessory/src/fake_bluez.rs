use std::collections::VecDeque;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use super::bluez::Bluetooth;
use super::bluez::BluezError;
use super::serial_port::SerialPortError;

#[derive(Clone, Default)]
pub struct FakeBluez {
    asked: Arc<Mutex<Vec<&'static str>>>,
    uuids: Vec<String>,
    serial_ports: Arc<Mutex<VecDeque<OwnedFd>>>,
}

impl FakeBluez {
    #[must_use]
    pub fn with_uuids(uuids: Vec<String>) -> FakeBluez {
        FakeBluez {
            uuids,
            ..FakeBluez::default()
        }
    }

    #[must_use]
    pub fn asked(&self) -> Vec<&'static str> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }

    pub fn serial_port_will_open(&self, socket: OwnedFd) {
        let serial_ports = self.serial_ports.lock();
        let mut serial_ports = serial_ports.unwrap_or_else(PoisonError::into_inner);
        serial_ports.push_back(socket);
    }

    fn note(&self, call: &'static str) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(call);
    }
}

impl Bluetooth for FakeBluez {
    async fn uuids(&self, _device: &str) -> Result<Vec<String>, BluezError> {
        self.note("UUIDs");
        Ok(self.uuids.clone())
    }

    async fn connect_profile(&self, _device: &str, _service: &str) -> Result<(), BluezError> {
        self.note("ConnectProfile");
        Ok(())
    }

    async fn disconnect_profile(&self, _device: &str, _service: &str) -> Result<(), BluezError> {
        self.note("DisconnectProfile");
        Ok(())
    }

    async fn open_serial_port(&self, _device: &str) -> Result<OwnedFd, BluezError> {
        self.note("OpenSerialPort");
        let serial_ports = self.serial_ports.lock();
        let mut serial_ports = serial_ports.unwrap_or_else(PoisonError::into_inner);
        let opened = serial_ports.pop_front();
        opened.ok_or_else(|| SerialPortError::lists_no_serial_port().into())
    }

    async fn unregister_profiles(&self) -> Result<(), BluezError> {
        self.note("UnregisterProfiles");
        Ok(())
    }
}
