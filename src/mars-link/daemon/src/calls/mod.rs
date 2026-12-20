mod call;
mod server;
mod words;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use mars_link_core::NodeHandle;
use mars_link_core::lock;
use mars_link_proto::PublicKey;
use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use zbus::Connection;

use self::call::DeviceCall;
use self::call::Held;
use self::call::View;
use self::server::BUS_NAME;
use self::server::OBJECT_PATH;
use self::server::Phone;
use crate::desktop_notice::Note;
use crate::desktop_notice::Notifier;
use crate::devices::Devices;
use crate::devices::device_name;
use crate::packet::CALL;
use crate::packet::CALL_ACTIVE;
use crate::packet::CALL_ENDED;
use crate::packet::CALL_PRESS;
use crate::packet::CALL_PRESSED;
use crate::packet::Packet;
use crate::presses::Press;
use crate::presses::Presses;

const QUEUE: usize = 64;
const OPEN_HERE: &str = "open_here";
const NO_ANSWER: &str = "no_answer";
const UNSUPPORTED: &str = "unsupported";
const NOT_PRESSED: &str = "not_pressed";

pub(super) enum Wish {
    Answer,
    HangUp,
}

pub(super) enum Told {
    Call,
    Ended,
    Active,
    Pressed,
}

impl Told {
    fn of(kind: &str) -> Option<Self> {
        Some(match kind {
            CALL => Self::Call,
            CALL_ENDED => Self::Ended,
            CALL_ACTIVE => Self::Active,
            CALL_PRESSED => Self::Pressed,
            _ => return None,
        })
    }
}

pub(super) enum Event {
    Told {
        peer: PublicKey,
        told: Told,
        body: Value,
    },
    Wish(Wish),
    DevicesChanged,
    Forgotten(String),
}

#[derive(Clone)]
pub(crate) struct Calls {
    events: mpsc::Sender<Event>,
}

impl Calls {
    pub(crate) fn start(
        bus: Connection,
        node: NodeHandle,
        devices: &Devices,
        notifier: Notifier,
    ) -> Self {
        let (events, received) = mpsc::channel(QUEUE);
        let forgetting = events.clone();
        devices.on_forget(move |device| {
            forgetting
                .try_send(Event::Forgotten(device.to_owned()))
                .ok();
        });
        let view = Arc::new(Mutex::new(View::default()));
        let phone = Phone::new(Arc::clone(&view), events.clone());
        tokio::spawn(async move {
            if let Err(error) = claim(&bus, phone).await {
                log::warn!("calls can't reach the desktop: {error}");
                return;
            }
            let actor = Actor {
                bus,
                node,
                notifier,
                view,
                held: Held::default(),
                presses: Presses::default(),
            };
            actor.run(received).await;
        });
        Self { events }
    }

    pub(crate) fn handles(kind: &str) -> bool {
        Told::of(kind).is_some()
    }

    pub(crate) fn on_packet(&self, peer: PublicKey, kind: &str, body: Value) {
        let Some(told) = Told::of(kind) else {
            return;
        };
        let event = Event::Told { peer, told, body };
        if let Err(mpsc::error::TrySendError::Full(event)) = self.events.try_send(event) {
            log::debug!("{peer} sent {kind} faster than calls keep up; waiting");
            let events = self.events.clone();
            tokio::spawn(async move {
                events.send(event).await.ok();
            });
        }
    }

    pub(crate) fn devices_changed(&self) {
        self.events.try_send(Event::DevicesChanged).ok();
    }
}

async fn claim(bus: &Connection, phone: Phone) -> zbus::Result<()> {
    bus.object_server().at(OBJECT_PATH, phone).await?;
    bus.request_name(BUS_NAME).await
}

struct Actor {
    bus: Connection,
    node: NodeHandle,
    notifier: Notifier,
    view: Arc<Mutex<View>>,
    held: Held,
    presses: Presses,
}

impl Actor {
    async fn run(mut self, mut events: mpsc::Receiver<Event>) {
        loop {
            tokio::select! {
                Some(event) = events.recv() => {
                    let before = self.held.view();
                    self.on_event(event).await;
                    let after = self.held.view();
                    if after != before {
                        self.publish(after).await;
                    }
                }
                press = self.presses.next_overdue() => {
                    let before = self.held.view();
                    self.press_overdue(&press).await;
                    let after = self.held.view();
                    if after != before {
                        self.publish(after).await;
                    }
                }
                else => return,
            }
        }
    }

    async fn on_event(&mut self, event: Event) {
        match event {
            Event::Told { peer, told, body } => match told {
                Told::Call => self.heard(peer, &body).await,
                Told::Ended => self.ended(peer, &body),
                Told::Active => self.active(peer, &body),
                Told::Pressed => self.pressed(peer, &body).await,
            },
            Event::Wish(wish) => self.wished(&wish).await,
            Event::DevicesChanged => self.keep_linked().await,
            Event::Forgotten(device) => self.held.drop_device(&device),
        }
    }

    async fn heard(&mut self, peer: PublicKey, body: &Value) {
        let Some(call) = DeviceCall::read(body, now_s()) else {
            log::debug!("{peer} sent a call that doesn't read");
            return;
        };
        let name = device_name(&self.node, peer).await;
        self.held.heard(&peer.to_string(), &name, call);
    }

    fn ended(&mut self, peer: PublicKey, body: &Value) {
        if let Some(key) = body.get("key").and_then(Value::as_str) {
            self.held.ended(&peer.to_string(), key);
        }
    }

    fn active(&mut self, peer: PublicKey, body: &Value) {
        let Some(keys) = body.get("keys").and_then(Value::as_array) else {
            return;
        };
        let keys: HashSet<String> = keys
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        self.held.keep_only(&peer.to_string(), &keys);
    }

    async fn keep_linked(&mut self) {
        let Ok(views) = self.node.devices().await else {
            return;
        };
        let linked: HashSet<String> = views
            .into_iter()
            .filter(mars_link_core::DeviceView::is_linked)
            .map(|view| view.key)
            .collect();
        self.held.keep_linked(&linked);
    }

    async fn wished(&mut self, wish: &Wish) {
        let Some((device, call, name)) = self.held.shown() else {
            return;
        };
        let what = match wish {
            Wish::Answer => match call.answer_press() {
                Some(what) => what,
                None => return,
            },
            Wish::HangUp => call.hang_up_press(),
        };
        let (device, key, name) = (device.to_owned(), call.key.clone(), name.to_owned());
        let Ok(peer) = device.parse::<PublicKey>() else {
            return;
        };
        let packet = Packet::new(CALL_PRESS, json!({ "key": key, "what": what }));
        if self
            .node
            .send(peer, packet.to_bytes())
            .await
            .unwrap_or(false)
        {
            self.presses.sent(&device, &key, what);
            return;
        }
        let title = format!("{name} isn't connected");
        self.notice(&title, "The call can be answered on the phone.")
            .await;
    }

    async fn pressed(&mut self, peer: PublicKey, body: &Value) {
        let (Some(key), Some(what)) = (
            body.get("key").and_then(Value::as_str),
            body.get("what").and_then(Value::as_str),
        ) else {
            return;
        };
        let device = peer.to_string();
        if !self.presses.answered(&device, key, what) {
            log::debug!("{peer} answered a call press nobody is waiting on");
            return;
        }
        let needs = body.get("needs").and_then(Value::as_str);
        let done = body.get("done").and_then(Value::as_bool);
        let (note, title) = match (needs, done) {
            (Some(OPEN_HERE), _) => (OPEN_HERE, words::open_here(&self.name_of(peer).await)),
            (Some(UNSUPPORTED), _) => (UNSUPPORTED, words::unsupported(&self.name_of(peer).await)),
            (_, Some(false)) => (NOT_PRESSED, words::not_pressed(&self.name_of(peer).await)),
            _ => return,
        };
        self.held.noted(&device, key, note);
        self.notice(&title, "").await;
    }

    async fn name_of(&self, peer: PublicKey) -> String {
        device_name(&self.node, peer).await
    }

    async fn press_overdue(&mut self, press: &Press) {
        let Ok(peer) = press.device.parse::<PublicKey>() else {
            return;
        };
        self.held.noted(&press.device, &press.key, NO_ANSWER);
        let name = self.name_of(peer).await;
        let body = words::maybe_not_pressed(&press.action);
        self.notice(&words::no_answer(&name), &body).await;
    }

    async fn notice(&self, summary: &str, body: &str) {
        self.notifier.show(Note::plain(summary, body)).await;
    }

    async fn publish(&self, view: View) {
        *lock(&self.view) = view;
        let Ok(iface) = self
            .bus
            .object_server()
            .interface::<_, Phone>(OBJECT_PATH)
            .await
        else {
            return;
        };
        let phone = iface.get().await;
        let emitter = iface.signal_emitter();
        if let Err(error) = phone.call_changed(emitter).await {
            log::debug!("a call change was not signalled: {error}");
        }
        phone.account_changed(emitter).await.ok();
    }
}

fn now_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or_default()
}
