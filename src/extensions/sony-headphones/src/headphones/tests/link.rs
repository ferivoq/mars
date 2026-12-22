use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream as PeerSocket;
use std::time::Duration;

use mars_ext::wire::FromExtension;
use mars_ext::wire::ToExtension;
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
use tokio::time::Instant;

use super::*;
use crate::frame;
use crate::headphones::wire::ACK_WITHIN;

const DEVICE: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_01";
const CALL: u64 = 7;
const ENDS_WITHIN: Duration = Duration::from_secs(30);
const POLL_EVERY: Duration = Duration::from_millis(5);
const QUESTIONS_OF_THE_XM3: usize = 17;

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

    async fn entry_where(&mut self, noise: &str) -> Value {
        loop {
            if let FromExtension::Publish { topic, value } = self.heard().await {
                assert_eq!(topic, Headphones::TOPIC);
                let entry = &value[DEVICE];
                if entry["link"] == "ready" && entry["noise"]["chosen"] == noise {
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

struct Peer {
    socket: UnixStream,
    host_seq: u8,
    device_seq: u8,
}

impl Peer {
    async fn reads(&mut self, expected: &[u8]) {
        let mut read = vec![0; expected.len()];
        let whole = self.socket.read_exact(&mut read).await;
        whole.expect("a frame to read");
        assert_eq!(read, expected);
    }

    async fn writes(&mut self, bytes: &[u8]) {
        let written = self.socket.write_all(bytes).await;
        written.expect("a frame to the extension");
    }

    async fn reads_a_command(&mut self, table: Table, payload: &[u8]) {
        let expected = frame::encoded(Kind::Data(table), self.host_seq, payload);
        self.reads(&expected).await;
    }

    fn ack(&mut self) -> Vec<u8> {
        self.host_seq = 1 - self.host_seq;
        frame::encoded(Kind::Ack, self.host_seq, &[])
    }

    async fn replies(&mut self, table: Table, payload: &[u8], ack_first: bool) {
        let data = frame::encoded(Kind::Data(table), self.device_seq, payload);
        let ack = self.ack();
        let both = if ack_first {
            [ack, data].concat()
        } else {
            [data, ack].concat()
        };
        self.writes(&both).await;
        self.device_seq = 1 - self.device_seq;
        let owed = frame::encoded(Kind::Ack, self.device_seq, &[]);
        self.reads(&owed).await;
    }
}

fn connected_row() -> ToExtension {
    ToExtension::Topic {
        topic: "bluetooth.devices".to_string(),
        value: json!([{
            "id": DEVICE,
            "connected": true,
            "product": {"id": XM3, "extension": "sony-headphones"},
        }]),
    }
}

async fn linked(bluez: &FakeBluez, bluez_events: &UnboundedSender<BluezEvent>) -> Peer {
    while !bluez.asked().contains(&"ConnectProfile") {
        time::sleep(POLL_EVERY).await;
    }
    let (socket, peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    assert!(bluez_events.send(opened).is_ok());
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    Peer {
        socket: UnixStream::from_std(peer).expect("a socket the runtime drives"),
        host_seq: 0,
        device_seq: 0,
    }
}

async fn answer_the_questions(peer: &mut Peer) {
    let mut model = connecting(XM3, SERVICE_V1);
    let questions = talk(&mut model, xm3_replies);
    assert_eq!(questions.len(), QUESTIONS_OF_THE_XM3);
    for (at, query) in questions.iter().enumerate() {
        let (table, payload) = query.payload();
        peer.reads_a_command(table, &payload).await;
        let reply = xm3_replies(*query).expect("every question has a reply");
        let last = at + 1 == questions.len();
        peer.replies(table, &reply, last).await;
    }
}

async fn conversation(
    mut core: CoreEnd,
    bluez: FakeBluez,
    bluez_events: UnboundedSender<BluezEvent>,
) {
    core.tell(connected_row()).await;
    let mut peer = linked(&bluez, &bluez_events).await;
    answer_the_questions(&mut peer).await;
    let entry = core.entry_where("anc").await;
    assert_eq!(entry["battery"]["single"], 100);

    let args = json!({"device": DEVICE, "control": "noise", "value": "off"});
    let op = "set".to_string();
    core.tell(ToExtension::Call { id: CALL, op, args }).await;
    core.done().await;
    let off = [0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00];
    peer.reads_a_command(Table::One, &off).await;
    let ack = peer.ack();
    peer.writes(&ack).await;
    peer.reads_a_command(Table::One, &[0x66, 0x02]).await;
    let reply = frame_in(XM3_NOISE_OFF_FRAME).payload;
    peer.replies(Table::One, &reply, false).await;
    core.entry_where("off").await;
}

async fn ignored_at_first(
    mut core: CoreEnd,
    bluez: FakeBluez,
    bluez_events: UnboundedSender<BluezEvent>,
) {
    core.tell(connected_row()).await;
    let began = Instant::now();
    let mut peer = linked(&bluez, &bluez_events).await;
    peer.reads_a_command(Table::One, &[0x00, 0x00]).await;
    answer_the_questions(&mut peer).await;
    assert!(began.elapsed() >= ACK_WITHIN);
    core.entry_where("anc").await;
}

async fn played<Spoken>(conversation: fn(CoreEnd, FakeBluez, UnboundedSender<BluezEvent>) -> Spoken)
where
    Spoken: Future<Output = ()>,
{
    let (ours, core_end) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (bluez_events, heard) = mpsc::unbounded_channel();
    let bluez = FakeBluez::with_uuids(vec![SERVICE_V1.to_string()]);
    let watcher = Watcher::<Headphones, FakeBluez>::over(core, bluez.clone(), heard);
    let core_end = CoreEnd(BufReader::new(core_end));
    let spoken = conversation(core_end, bluez, bluez_events);
    tokio::select! {
        ended = watcher.run(events) => panic!("the watcher ended first: {ended:?}"),
        spoken = time::timeout(ENDS_WITHIN, spoken) => spoken.expect("an end in time"),
    }
}

#[tokio::test]
async fn a_connected_headphone_is_read_and_set_through_core() {
    played(conversation).await;
}

#[tokio::test]
async fn a_first_question_nobody_answers_is_asked_again_over_the_link() {
    played(ignored_at_first).await;
}
