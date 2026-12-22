mod accessory;
mod attempt;
mod battery;
mod bluez;
pub mod choices;
mod device;
#[cfg(any(test, feature = "fake"))]
mod fake_bluez;
mod gatt;
mod link;
mod refused;
mod rfcomm;
mod run;
mod serial_port;
mod socket;
#[cfg(test)]
mod test_accessory;
mod transport;
mod watcher;

use anyhow::Context;
use mars_ext::Core;
use mars_ext::Events;
use tokio::sync::mpsc;

pub use accessory::Accessory;
pub use accessory::Deframer;
pub use accessory::NeverSent;
pub use accessory::Taken;
pub use battery::Battery;
pub use battery::Cell;
pub use bluez::Bluetooth;
pub use bluez::BluezError;
pub use bluez::BluezEvent;
pub use bluez::BluezLeft;
#[cfg(any(test, feature = "fake"))]
pub use fake_bluez::FakeBluez;
pub use gatt::Characteristics;
#[cfg(any(test, feature = "fake"))]
pub use gatt::FakeLe;
pub use gatt::Found;
pub use gatt::Gatt;
pub use gatt::Heard;
pub use gatt::Operation;
pub use gatt::le_bluetooth::Advert;
pub use gatt::le_bluetooth::Call;
pub use gatt::le_bluetooth::Change;
pub use gatt::le_bluetooth::Flag;
pub use gatt::le_bluetooth::LeBluetooth;
pub use gatt::le_bluetooth::Listed;
pub use link::Link;
pub use link::Retry;
pub use refused::Refused;
pub use run::run;
pub use serial_port::SERIAL_PORT_SERVICE;
pub use serial_port::SerialPortError;
pub use socket::Services;
pub use socket::Socket;
pub use transport::Boundary;
pub use transport::Leaving;
pub use transport::NotSetUp;
pub use transport::Stack;
pub use transport::Target;
pub use transport::Transport;
pub use transport::Unopened;
pub use transport::Unwritten;
pub use watcher::Watcher;

pub async fn serve<A: Accessory>(core: Core, events: Events) -> anyhow::Result<()> {
    let (heard, bluez_events) = mpsc::unbounded_channel();
    let bluez = <A::Transport as Transport>::bluez(A::LINKED_BY, heard)
        .await
        .context("reaching BlueZ for the accessory")?;
    Watcher::<A, _>::over(core, bluez, bluez_events)
        .run(events)
        .await
}
