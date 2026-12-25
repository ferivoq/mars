mod address;
mod records;
mod sdp;
mod socket;

use std::io;
use std::os::fd::OwnedFd;
use std::time::Duration;

pub(crate) use address::Address;
use sdp::Lookup;
use sdp::Step;
use sdp::Unusable;
use socket::Port;
use thiserror::Error;

use super::rfcomm::Stream;

pub const SERIAL_PORT_SERVICE: &str = "00001101-0000-1000-8000-00805f9b34fb";
const SERVICE_DISCOVERY: u16 = 1;
const ANSWER_BYTES: usize = 2048;

#[derive(Debug, Error)]
pub enum SerialPortError {
    #[error("{0} names no Bluetooth address")]
    NoAddress(String),
    #[error("the accessory is not connected")]
    NotConnectedToUs,
    #[error("asking the accessory where its serial port is: {0}")]
    NotAsked(io::Error),
    #[error("the accessory's answer about its serial port {0}")]
    Answer(String),
    #[error("connecting to the accessory's serial port on channel {channel}: {error}")]
    NotConnected { channel: u8, error: io::Error },
    #[error("the accessory's serial port did not open within {} s", .0.as_secs())]
    NotInTime(Duration),
}

impl From<Unusable> for SerialPortError {
    fn from(unusable: Unusable) -> SerialPortError {
        SerialPortError::Answer(unusable.to_string())
    }
}

#[cfg(any(test, feature = "fake"))]
impl SerialPortError {
    #[must_use]
    pub(crate) fn lists_no_serial_port() -> SerialPortError {
        Unusable::NoSerialPort.into()
    }
}

#[must_use]
pub(crate) fn is_the_service(service: &str) -> bool {
    service.eq_ignore_ascii_case(SERIAL_PORT_SERVICE)
}

pub(crate) fn only_while_connected(connected: bool) -> Result<(), SerialPortError> {
    if connected {
        Ok(())
    } else {
        Err(SerialPortError::NotConnectedToUs)
    }
}

pub(crate) async fn open(adapter: Address, device: Address) -> Result<OwnedFd, SerialPortError> {
    let channel = channel_of(adapter, device).await?;
    let connecting = socket::connected(adapter, device, Port::Rfcomm(channel));
    match connecting.await {
        Ok(socket) => Ok(socket.into_inner()),
        Err(error) => Err(SerialPortError::NotConnected { channel, error }),
    }
}

async fn channel_of(adapter: Address, device: Address) -> Result<u8, SerialPortError> {
    let asking = socket::connected(adapter, device, Port::L2cap(SERVICE_DISCOVERY));
    let socket = asking.await.map_err(SerialPortError::NotAsked)?;
    let stream = Stream::registered(socket);
    let mut lookup = Lookup::default();
    let mut answer = [0; ANSWER_BYTES];
    loop {
        let asked = stream.write_frame(&lookup.request()).await;
        asked.map_err(SerialPortError::NotAsked)?;
        let heard = stream.read(&mut answer).await;
        let count = heard.map_err(SerialPortError::NotAsked)?;
        match lookup.answered(answer.get(..count).unwrap_or_default()) {
            Ok(Step::AskAgain) => {}
            Ok(Step::Channel(channel)) => return Ok(channel),
            Err(unusable) => return Err(unusable.into()),
        }
    }
}

#[cfg(test)]
mod tests;
