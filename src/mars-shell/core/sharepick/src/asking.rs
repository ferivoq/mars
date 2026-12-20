use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use mars_core_proto::client::Client;
use mars_core_proto::{Role, paths};

use crate::offer::Offer;
use crate::selection;

const CORE_ANSWERS_WITHIN: Duration = Duration::from_secs(1);
const PICKED_WITHIN: Duration = Duration::from_mins(2);
const PICK: &str = "share.pick";
const CANCELED: &str = "canceled";
const BUSY: &str = "busy";

pub(crate) enum Picked {
    Chosen(String),
    Dismissed,
    Unavailable,
}

pub(crate) fn picked(offer: &Offer) -> Picked {
    let Some(mut client) = connect() else {
        return Picked::Unavailable;
    };
    let (sender, receiver) = mpsc::channel();
    let args = offer.to_args();
    thread::spawn(move || {
        sender.send(client.call(PICK, args)).ok();
    });
    let Ok(called) = receiver.recv_timeout(PICKED_WITHIN) else {
        return Picked::Dismissed;
    };
    match called {
        Ok(Ok(answer)) => selection::line(&answer).map_or(Picked::Unavailable, Picked::Chosen),
        Ok(Err(refusal)) if [CANCELED, BUSY].contains(&refusal.code.as_str()) => Picked::Dismissed,
        Ok(Err(_)) | Err(_) => Picked::Unavailable,
    }
}

fn connect() -> Option<Client> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        if let Ok(client) = Client::connect(&paths::live_dir().join(paths::SOCKET), Role::Ctl) {
            sender.send(client).ok();
        }
    });
    receiver.recv_timeout(CORE_ANSWERS_WITHIN).ok()
}
