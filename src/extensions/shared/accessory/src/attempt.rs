use mars_ext::util::send_if_listening;
use tokio::sync::mpsc::UnboundedSender;

use super::transport::NotSetUp;
use super::transport::Stack;
use super::transport::Target;
use super::transport::Transport;
use super::transport::Unopened;

#[derive(Clone)]
pub(crate) struct Attempt {
    pub(crate) device: String,
    pub(crate) serial: u64,
}

pub(crate) enum LinkEvent<T: Transport> {
    ServicesRead {
        attempt: Attempt,
        uuids: Vec<String>,
    },
    Opened {
        attempt: Attempt,
        handle: T::Handle,
    },
    NeedsSetup {
        attempt: Attempt,
    },
    NotOpened {
        attempt: Attempt,
        why: String,
    },
    Heard {
        attempt: Attempt,
        message: T::Message,
    },
    Closed {
        attempt: Attempt,
    },
    SetUp {
        device: String,
        outcome: Result<(), NotSetUp>,
    },
}

pub(crate) async fn read_services<T: Transport, B: Stack<T>>(
    bluez: B,
    attempt: Attempt,
    events: UnboundedSender<LinkEvent<T>>,
) {
    let event = match bluez.uuids(&attempt.device).await {
        Ok(uuids) => LinkEvent::ServicesRead { attempt, uuids },
        Err(error) => {
            let why = format!("reading its services: {error}");
            LinkEvent::NotOpened { attempt, why }
        }
    };
    send_if_listening(&events, event);
}

pub(crate) async fn open<T: Transport, B: Stack<T>>(
    bluez: B,
    attempt: Attempt,
    named: T::Named,
    uuids: Vec<String>,
    events: UnboundedSender<LinkEvent<T>>,
) {
    let target = Target {
        device: &attempt.device,
        named,
        uuids: &uuids,
    };
    let event = match bluez.open(target).await {
        Ok(Some(handle)) => LinkEvent::Opened { attempt, handle },
        Ok(None) => return,
        Err(Unopened::NeedsSetup) => LinkEvent::NeedsSetup { attempt },
        Err(Unopened::Failed(why)) => LinkEvent::NotOpened { attempt, why },
    };
    send_if_listening(&events, event);
}

pub(crate) async fn set_up<T: Transport, B: Stack<T>>(
    bluez: B,
    device: String,
    named: T::Named,
    events: UnboundedSender<LinkEvent<T>>,
) {
    let outcome = bluez.set_up(&device, named).await;
    send_if_listening(&events, LinkEvent::SetUp { device, outcome });
}

pub(crate) async fn listen<T: Transport>(
    mut source: T::Source,
    attempt: Attempt,
    events: UnboundedSender<LinkEvent<T>>,
) {
    loop {
        match T::next(&mut source).await {
            Ok(Some(message)) => {
                log::debug!("{}: heard {message:?}", attempt.device);
                let attempt = attempt.clone();
                send_if_listening(&events, LinkEvent::Heard { attempt, message });
            }
            Ok(None) => break,
            Err(error) => {
                log::info!(
                    "{}: the link to the accessory broke: {error}",
                    attempt.device
                );
                break;
            }
        }
    }
    send_if_listening(&events, LinkEvent::Closed { attempt });
}
