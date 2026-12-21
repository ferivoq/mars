use std::os::fd::OwnedFd;
use std::sync::Arc;

use mars_ext::util::send_if_listening;
use tokio::sync::mpsc::UnboundedSender;

use super::bluez::Bluetooth;
use super::bluez::BluezLeft;
use super::frame::Frame;
use super::frame::Frames;
use super::model::Model;
use super::rfcomm::Stream;

const READ_BYTES: usize = 1024;

#[derive(Clone)]
pub(super) struct Attempt {
    pub device: String,
    pub serial: u64,
}

pub(super) enum LinkEvent {
    Identified { attempt: Attempt, model: Model },
    NotOpened { attempt: Attempt, why: String },
    Heard { attempt: Attempt, frame: Frame },
    Closed { attempt: Attempt },
    Opened { device: String, socket: OwnedFd },
    DisconnectAsked { device: String },
    BluezLeft(BluezLeft),
}

pub(super) async fn open<B: Bluetooth>(
    bluez: B,
    attempt: Attempt,
    product: String,
    events: UnboundedSender<LinkEvent>,
) {
    let device = attempt.device.as_str();
    let model = match bluez.model_id(device).await {
        Ok(id) => Model::known(id, &product),
        Err(error) => {
            let why = format!("reading its services: {error}");
            send_if_listening(&events, LinkEvent::NotOpened { attempt, why });
            return;
        }
    };
    let identified = LinkEvent::Identified {
        attempt: attempt.clone(),
        model,
    };
    send_if_listening(&events, identified);
    if model.features().is_none() {
        return;
    }
    if let Err(error) = bluez.connect_profile(device).await {
        let why = error.to_string();
        send_if_listening(&events, LinkEvent::NotOpened { attempt, why });
    }
}

pub(super) async fn listen(
    stream: Arc<Stream>,
    attempt: Attempt,
    events: UnboundedSender<LinkEvent>,
) {
    let mut frames = Frames::default();
    let mut read = [0; READ_BYTES];
    loop {
        match stream.read(&mut read).await {
            Ok(0) => break,
            Ok(count) => frames.received(&read[..count]),
            Err(error) => {
                log::info!("{}: the link to the earbuds broke: {error}", attempt.device);
                break;
            }
        }
        for frame in frames.by_ref() {
            log::debug!(
                "{}: heard {:#04x} {:02x?}",
                attempt.device,
                frame.id,
                frame.payload
            );
            let attempt = attempt.clone();
            send_if_listening(&events, LinkEvent::Heard { attempt, frame });
        }
    }
    send_if_listening(&events, LinkEvent::Closed { attempt });
}
