use mars_ext::util::send_if_listening;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;

use super::Heard;
use super::le_bluetooth::LeBluetooth;
use crate::bluez::BluezError;

pub(super) struct Wanted {
    pub(super) characteristic: &'static str,
    pub(super) path: String,
}

pub(super) struct Reads {
    pub(super) wanted: UnboundedSender<Wanted>,
    pub(super) heard: UnboundedReceiver<Heard>,
}

pub(super) fn begun<G: LeBluetooth>(bluez: G) -> Reads {
    let (wanted, queued) = mpsc::unbounded_channel();
    let (to_link, heard) = mpsc::unbounded_channel();
    tokio::spawn(one_at_a_time(bluez, queued, to_link));
    Reads { wanted, heard }
}

async fn one_at_a_time<G: LeBluetooth>(
    bluez: G,
    mut queued: UnboundedReceiver<Wanted>,
    to_link: UnboundedSender<Heard>,
) {
    while let Some(Wanted {
        characteristic,
        path,
    }) = queued.recv().await
    {
        let read = tokio::select! {
            biased;
            () = to_link.closed() => return,
            read = bluez.read(&path) => read,
        };
        let is_silent = matches!(read, Err(BluezError::Unanswered(_)));
        let heard = match read {
            Ok(value) => Heard::Value {
                characteristic,
                value,
            },
            Err(error) => {
                log::info!("reading {characteristic} of the accessory: {error}");
                Heard::ReadFailed { characteristic }
            }
        };
        send_if_listening(&to_link, heard);
        if is_silent {
            fail_the_rest(&mut queued, &to_link);
        }
    }
}

fn fail_the_rest(queued: &mut UnboundedReceiver<Wanted>, to_link: &UnboundedSender<Heard>) {
    while let Ok(Wanted { characteristic, .. }) = queued.try_recv() {
        send_if_listening(to_link, Heard::ReadFailed { characteristic });
    }
}
