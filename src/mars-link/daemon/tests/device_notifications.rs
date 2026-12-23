#![expect(clippy::unwrap_used, reason = "tests stop at the first surprise")]
#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the arguments a fake ignores"
)]

use std::collections::HashMap;
use std::time::Duration;

use mars_link_proto::PairingCode;
use mars_link_proto::RecordReader;
use mars_link_proto::Session;
use serde_json::Value;
use serde_json::json;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time;
use zbus::Connection;
use zbus::Proxy;
use zbus::interface;
use zbus::zvariant;
use zbus::zvariant::OwnedValue;

mod common;

use common::Running;
use common::WAIT;
use common::announce_and_be_dialled;
use common::identity_dialled_by;
use common::link_proxy;
use common::pair;
use common::read_record;
use common::send_packet;
use common::wait_until_linked;

const NOTE: &str = "mars.notification";
const RESEND: &str = "mars.notification.resend";
const MOST_SHOWN: u64 = 40;
const POSTED_MS: u64 = 1_797_859_827_040;
const QUIET_FOR: Duration = Duration::from_secs(1);
const PNG: &str = "iVBORw0KGgo=";
const PNG_HASH: &str = "4c4b6a3be1314ab8";

#[derive(Debug)]
struct Shown {
    id: u32,
    replaces: u32,
    body: String,
    hints: HashMap<String, OwnedValue>,
}

#[derive(Debug)]
enum Heard {
    Shown(Shown),
    Closed(u32),
}

struct NoticeServer {
    heard: mpsc::UnboundedSender<Heard>,
    last_id: u32,
}

#[interface(name = "org.freedesktop.Notifications")]
impl NoticeServer {
    #[expect(
        clippy::too_many_arguments,
        reason = "the Notify call has eight arguments"
    )]
    fn notify(
        &mut self,
        _app: &str,
        replaces: u32,
        _icon: &str,
        _summary: &str,
        body: &str,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _timeout: i32,
    ) -> u32 {
        let id = if replaces == 0 {
            self.last_id += 1;
            self.last_id
        } else {
            replaces
        };
        let shown = Shown {
            id,
            replaces,
            body: body.to_owned(),
            hints,
        };
        self.heard.send(Heard::Shown(shown)).unwrap();
        id
    }

    fn close_notification(&mut self, id: u32) {
        self.heard.send(Heard::Closed(id)).unwrap();
    }
}

struct Desk {
    _running: Running,
    _server: Connection,
    heard: mpsc::UnboundedReceiver<Heard>,
    proxy: Proxy<'static>,
    device: String,
    stream: TcpStream,
    records: RecordReader,
    session: Session,
}

impl Desk {
    async fn with_a_linked_device(test: &str) -> Self {
        let name = format!("mars-link-{test}-test-{}", std::process::id());
        let (running, address) = common::spawn(&name, |daemon, state| {
            daemon.arg("--state").arg(state);
        });
        let (sender, heard) = mpsc::unbounded_channel();
        let server = NoticeServer {
            heard: sender,
            last_id: 0,
        };
        let server = zbus::connection::Builder::address(address.as_str())
            .unwrap()
            .name("org.freedesktop.Notifications")
            .unwrap()
            .serve_at("/org/freedesktop/Notifications", server)
            .unwrap()
            .build()
            .await
            .unwrap();
        let proxy = link_proxy(&address).await;
        let code: String = proxy.call("StartPairing", &()).await.unwrap();
        let laptop = code.parse::<PairingCode>().unwrap().laptop;
        let _: () = proxy.call("CancelPairing", &()).await.unwrap();
        let device = identity_dialled_by(&laptop);
        let (code, paired) = pair(&proxy, &device).await;
        let (stream, records, session) = announce_and_be_dialled(&device, &code, &paired).await;
        wait_until_linked(&proxy).await;
        Self {
            _running: running,
            _server: server,
            heard,
            proxy,
            device: device.public().to_string(),
            stream,
            records,
            session,
        }
    }

    async fn send(&mut self, kind: &str, body: Value) {
        send_packet(&mut self.stream, &mut self.session.sealer, kind, body).await;
    }

    async fn asked_to(&mut self, kind: &str) {
        let asked = async {
            loop {
                let record = read_record(&mut self.stream, &mut self.records).await;
                let message = self.session.opener.open(&record).unwrap();
                let packet = message.and_then(|m| serde_json::from_slice::<Value>(&m).ok());
                if packet.is_some_and(|packet| packet["type"] == kind) {
                    return;
                }
            }
        };
        time::timeout(WAIT, asked).await.unwrap();
    }

    async fn shows_notifications(&self, on: bool) {
        let paired: bool = self
            .proxy
            .call("SetShowsNotifications", &(&self.device, on))
            .await
            .unwrap();
        assert!(paired);
    }

    async fn next(&mut self) -> Heard {
        time::timeout(WAIT, self.heard.recv())
            .await
            .unwrap()
            .unwrap()
    }

    async fn next_shown(&mut self) -> Shown {
        match self.next().await {
            Heard::Shown(shown) => shown,
            Heard::Closed(id) => panic!("{id} was closed instead"),
        }
    }

    async fn next_closed(&mut self) -> u32 {
        match self.next().await {
            Heard::Closed(id) => id,
            Heard::Shown(shown) => panic!("{shown:?} instead"),
        }
    }
}

fn note(key: &str, text: &str, posted: u64, silent: bool) -> Value {
    json!({
        "key": key,
        "app": "org.example.chat",
        "appName": "Chat",
        "title": "Alice",
        "text": text,
        "silent": silent,
        "clearable": true,
        "posted": posted,
    })
}

#[tokio::test(flavor = "current_thread")]
async fn an_old_note_asks_for_no_toast_and_a_resent_one_is_not_shown_again() {
    let mut desk = Desk::with_a_linked_device("quiet-notes").await;
    desk.send(NOTE, note("old", "hi", POSTED_MS, true)).await;
    let old = desk.next_shown().await;
    assert_eq!(*old.hints["x-mars-no-toast"], zvariant::Value::Bool(true));
    assert_eq!(
        *old.hints["x-mars-posted-ms"],
        zvariant::Value::U64(POSTED_MS)
    );

    desk.send("mars.notification.active", json!({ "keys": ["old"] }))
        .await;
    desk.send(NOTE, note("old", "hi", POSTED_MS, true)).await;
    desk.send(NOTE, note("new", "news", POSTED_MS + 1, false))
        .await;
    let new = desk.next_shown().await;
    assert_eq!(new.body, "news", "the resent one stays as it is");
    assert!(!new.hints.contains_key("x-mars-no-toast"));

    desk.send(NOTE, note("old", "changed", POSTED_MS + 2, true))
        .await;
    let changed = desk.next_shown().await;
    assert_eq!((changed.id, changed.replaces), (old.id, old.id));

    let failed = json!({ "key": "old", "error": "The app didn't take the reply" });
    desk.send("mars.notification.replied", failed).await;
    let failed = desk.next_shown().await;
    assert_eq!(failed.replaces, old.id);
    assert!(failed.hints.contains_key("x-mars-reply-error"));
    assert!(
        !failed.hints.contains_key("x-mars-no-toast"),
        "a failed reply pops up"
    );

    desk.send("mars.notification.active", json!({ "keys": ["new"] }))
        .await;
    assert_eq!(desk.next_closed().await, old.id);
}

#[tokio::test(flavor = "current_thread")]
async fn a_device_whose_notifications_are_hidden_shows_none_until_shown_again() {
    let mut desk = Desk::with_a_linked_device("hidden-notes").await;
    let able = json!({ "incomingCapabilities": [RESEND], "outgoingCapabilities": [NOTE] });
    desk.send("mars.capabilities", able).await;
    desk.send(NOTE, note("first", "hi", POSTED_MS, false)).await;
    let first = desk.next_shown().await;

    desk.shows_notifications(false).await;
    assert_eq!(desk.next_closed().await, first.id);
    desk.send(NOTE, note("hidden", "unseen", POSTED_MS + 1, false))
        .await;
    time::sleep(QUIET_FOR).await;
    assert!(desk.heard.is_empty(), "nothing shows while hidden");

    desk.shows_notifications(true).await;
    desk.asked_to(RESEND).await;
    desk.send(NOTE, note("later", "seen", POSTED_MS + 2, false))
        .await;
    assert_eq!(desk.next_shown().await.body, "seen");
}

#[tokio::test(flavor = "current_thread")]
async fn a_full_device_closes_its_oldest_note_for_a_newer_one() {
    let mut desk = Desk::with_a_linked_device("full-device").await;
    let mut ids = Vec::new();
    for n in 0..MOST_SHOWN {
        desk.send(NOTE, note(&n.to_string(), "hi", POSTED_MS + n, true))
            .await;
        ids.push(desk.next_shown().await.id);
    }
    desk.send(NOTE, note("too old", "too old", POSTED_MS - 1, true))
        .await;
    desk.send(NOTE, note("newer", "newer", POSTED_MS + MOST_SHOWN, false))
        .await;
    assert_eq!(desk.next_closed().await, ids[0]);
    assert_eq!(desk.next_shown().await.body, "newer");
}

#[tokio::test(flavor = "current_thread")]
async fn an_icon_that_comes_late_joins_its_note_without_another_toast() {
    let mut desk = Desk::with_a_linked_device("late-icon").await;
    let mut news = note("new", "news", POSTED_MS, false);
    news["icon"] = PNG_HASH.into();
    desk.send(NOTE, news).await;
    let first = desk.next_shown().await;
    assert!(!first.hints.contains_key("x-mars-no-toast"));
    assert!(!first.hints.contains_key("image-path"));

    let icon = json!({ "app": "org.example.chat", "icon": PNG_HASH, "png": PNG });
    desk.send("mars.notification.icon", icon).await;
    let again = desk.next_shown().await;
    assert_eq!(again.replaces, first.id);
    assert!(again.hints.contains_key("image-path"));
    assert_eq!(*again.hints["x-mars-no-toast"], zvariant::Value::Bool(true));
}
