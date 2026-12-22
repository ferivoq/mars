use std::future;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream as PeerSocket;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mars_ext::wire::FromExtension;
use mars_ext::wire::ToExtension;
use mars_ext_accessory::Bluetooth;
use mars_ext_accessory::BluezError;
use mars_ext_accessory::BluezEvent;
use mars_ext_accessory::FakeBluez;
use mars_ext_accessory::Watcher;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time;

use super::*;

const DEVICE: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_01";
const CALL: u64 = 7;
const ENDS_WITHIN: Duration = Duration::from_secs(30);
const POLL_EVERY: Duration = Duration::from_millis(5);

#[derive(Clone, Default)]
struct ReadsAfterTheSocket {
    socket_came: Arc<AtomicBool>,
    profile_connected: Arc<AtomicBool>,
}

impl Bluetooth for ReadsAfterTheSocket {
    async fn uuids(&self, _device: &str) -> Result<Vec<String>, BluezError> {
        if !self.socket_came.load(Ordering::Relaxed) {
            future::pending::<()>().await;
        }
        Ok(vec![LIBERTY_4_NC_SERVICE.to_string()])
    }

    async fn connect_profile(&self, _device: &str, _service: &str) -> Result<(), BluezError> {
        self.profile_connected.store(true, Ordering::Relaxed);
        Ok(())
    }

    async fn disconnect_profile(&self, _device: &str, _service: &str) -> Result<(), BluezError> {
        Ok(())
    }

    async fn open_serial_port(&self, _device: &str) -> Result<OwnedFd, BluezError> {
        future::pending().await
    }

    async fn unregister_profiles(&self) -> Result<(), BluezError> {
        Ok(())
    }
}

struct CoreEnd(BufReader<UnixStream>);

impl CoreEnd {
    async fn tell(&mut self, message: ToExtension) {
        let written = self.0.get_mut().write_all(&message.encode()).await;
        written.expect("a line to the extension");
    }

    async fn heard(&mut self) -> FromExtension {
        let mut line = String::new();
        let read = self.0.read_line(&mut line).await;
        read.expect("a line from the extension");
        FromExtension::decode(line.as_bytes()).expect("a message")
    }

    async fn link_is(&mut self, word: &str) {
        loop {
            if let FromExtension::Publish { value, .. } = self.heard().await
                && value[DEVICE]["link"] == word
            {
                return;
            }
        }
    }

    async fn entry_where(&mut self, noise_mode: &str) -> Value {
        loop {
            if let FromExtension::Publish { topic, value } = self.heard().await {
                assert_eq!(topic, Soundcore::TOPIC);
                let entry = &value[DEVICE];
                if entry["link"] == "ready" && entry["noise"]["chosen"] == noise_mode {
                    return entry.clone();
                }
            }
        }
    }

    async fn done(&mut self) {
        loop {
            match self.heard().await {
                FromExtension::Done { id, .. } => {
                    assert_eq!(id, CALL);
                    return;
                }
                FromExtension::Failed { code, msg, .. } => panic!("{code}: {msg}"),
                FromExtension::Note { .. }
                | FromExtension::Call { .. }
                | FromExtension::Publish { .. } => {}
            }
        }
    }
}

fn connected_row() -> ToExtension {
    ToExtension::Topic {
        topic: "bluetooth.devices".to_string(),
        value: json!([{
            "id": DEVICE,
            "connected": true,
            "product": {"id": LIBERTY_4_NC_PRODUCT, "extension": "soundcore"},
        }]),
    }
}

async fn written_to(peer: &mut UnixStream, expected: &[u8]) {
    let mut read = vec![0; expected.len()];
    peer.read_exact(&mut read).await.expect("a frame to read");
    assert_eq!(read, expected);
}

async fn linked(
    bluez: &FakeBluez,
    bluez_events: &UnboundedSender<BluezEvent>,
    on_try: usize,
) -> UnixStream {
    while profile_connects(bluez) < on_try {
        time::sleep(POLL_EVERY).await;
    }
    opened(bluez_events)
}

fn profile_connects(bluez: &FakeBluez) -> usize {
    let asked = bluez.asked();
    let connects = asked.iter().filter(|call| **call == "ConnectProfile");
    connects.count()
}

fn opened(bluez_events: &UnboundedSender<BluezEvent>) -> UnixStream {
    let (socket, peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    assert!(bluez_events.send(opened).is_ok());
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    UnixStream::from_std(peer).expect("a socket the runtime drives")
}

async fn conversation(
    mut core: CoreEnd,
    bluez: FakeBluez,
    bluez_events: UnboundedSender<BluezEvent>,
) {
    core.tell(connected_row()).await;
    let mut peer = linked(&bluez, &bluez_events, 1).await;
    let ask = frame::to_device(command::STATE, &[]);
    written_to(&mut peer, &ask).await;
    let written = peer.write_all(LIBERTY_4_NC_STATE).await;
    written.expect("a state to the extension");
    let entry = core.entry_where("anc").await;
    assert_eq!(entry["battery"]["right"], 80);

    let args = json!({"device": DEVICE, "control": "noise", "value": "transparency"});
    let op = "set".to_string();
    core.tell(ToExtension::Call { id: CALL, op, args }).await;
    core.done().await;
    let body = [0x01, 0x50, 0x01, 0x00, 0x01, 0x01, 0x03];
    let sent = frame::to_device(command::SET_SOUND_MODES, &body);
    written_to(&mut peer, &sent).await;
    core.entry_where("transparency").await;
}

async fn socket_before_services(
    mut core: CoreEnd,
    bluez: ReadsAfterTheSocket,
    bluez_events: UnboundedSender<BluezEvent>,
) {
    core.tell(connected_row()).await;
    core.link_is("connecting").await;
    bluez.socket_came.store(true, Ordering::Relaxed);
    let mut peer = opened(&bluez_events);
    written_to(&mut peer, &frame::to_device(command::STATE, &[])).await;
    let written = peer.write_all(LIBERTY_4_NC_STATE).await;
    written.expect("a state to the extension");
    let entry = core.entry_where("anc").await;
    assert_eq!(entry["battery"]["case"], 40);
    assert!(!bluez.profile_connected.load(Ordering::Relaxed));
}

async fn silence(mut core: CoreEnd, bluez: FakeBluez, bluez_events: UnboundedSender<BluezEvent>) {
    core.tell(connected_row()).await;
    let mut silent = linked(&bluez, &bluez_events, 1).await;
    let ask = frame::to_device(command::STATE, &[]);
    written_to(&mut silent, &ask).await;
    written_to(&mut silent, &ask).await;
    let mut rest = Vec::new();
    let closed = silent.read_to_end(&mut rest).await;
    closed.expect("a socket closed from the other end");
    assert!(rest.is_empty());

    let mut peer = linked(&bluez, &bluez_events, 2).await;
    written_to(&mut peer, &ask).await;
    let written = peer.write_all(LIBERTY_4_NC_STATE).await;
    written.expect("a state to the extension");
    core.entry_where("anc").await;
}

async fn run_with<B, Spoken>(
    bluez: B,
    speak: impl FnOnce(CoreEnd, B, UnboundedSender<BluezEvent>) -> Spoken,
) where
    B: Bluetooth,
    Spoken: Future<Output = ()>,
{
    let (ours, core_end) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (bluez_events, heard) = mpsc::unbounded_channel();
    let watcher = Watcher::<Soundcore, B>::over(core, bluez.clone(), heard);
    let core_end = CoreEnd(BufReader::new(core_end));
    let spoken = speak(core_end, bluez, bluez_events);
    tokio::select! {
        ended = watcher.run(events) => panic!("the watcher ended first: {ended:?}"),
        in_time = time::timeout(ENDS_WITHIN, spoken) => in_time.expect("an end in time"),
    }
}

#[tokio::test]
async fn a_connected_device_is_read_and_set_through_core() {
    let bluez = FakeBluez::with_uuids(vec![LIBERTY_4_NC_SERVICE.to_string()]);
    run_with(bluez, conversation).await;
}

#[tokio::test]
async fn a_socket_that_comes_before_the_services_are_read_is_asked_once_they_are() {
    run_with(ReadsAfterTheSocket::default(), socket_before_services).await;
}

#[tokio::test]
async fn a_device_that_never_answers_is_asked_twice_then_dropped_and_tried_again() {
    let bluez = FakeBluez::with_uuids(vec![LIBERTY_4_NC_SERVICE.to_string()]);
    run_with(bluez, silence).await;
}
