use std::sync::Arc;
use std::time::Duration;

use mars_link_proto::PublicKey;
use serde_json::json;
use tokio::task::JoinHandle;
use tokio::time;
use zbus::Connection;

use super::Actor;
use super::Event;
use super::Events;
use super::Reply;
use super::Taking;
use super::Wish;
use super::hands_free;
use super::hands_free::Failure;
use super::hands_free::Here;
use super::hands_free::Link;
use super::hands_free::Taken;
use super::lines::any_call;
use super::lines::listed;
use super::over;
use super::over::End;
use super::transport;
use super::uplink;
use super::words;
use crate::bluetooth::BluetoothRoute;
use crate::packet::CALL_PRESS;
use crate::packet::Packet;

const ONLY_ON_PHONE: &str = "Answer on your phone";
const PREVIOUS_LIMIT: Duration = Duration::from_secs(6);

impl Actor {
    pub(super) async fn wished(&mut self, wish: Wish) {
        match wish {
            Wish::Answer(reply) => self.answer(reply),
            Wish::HangUp => self.hang_up().await,
            Wish::Mute(on) => self.mute(on),
        }
    }

    fn answer(&mut self, reply: Reply) {
        let own = self.view().own;
        if own.taking {
            reply.send(Err(words::TAKING.to_owned())).ok();
            return;
        }
        let Some((device, call, device_name)) = self.held.shown().filter(|_| own.answer) else {
            reply.send(Err(ONLY_ON_PHONE.to_owned())).ok();
            return;
        };
        let (device, call, device_name) = (device.to_owned(), call.clone(), device_name.to_owned());
        let route = self.bluetooth.clone();
        let address = route.as_ref().and_then(|route| route.address(&device));
        let (Some(route), Some(address)) = (route, address) else {
            reply.send(Err(ONLY_ON_PHONE.to_owned())).ok();
            return;
        };
        self.generation += 1;
        let id = self.generation;
        let link = Arc::new(Link::default());
        let task = Take {
            bus: self.bus.clone(),
            events: self.events.clone(),
            route,
            device: device.clone(),
            address: address.clone(),
            number: call.number.clone(),
            link: Arc::clone(&link),
            previous: self.releasing.take(),
            id,
        };
        self.taking = Some(Taking {
            id,
            device,
            device_name,
            call,
            address,
            handle: tokio::spawn(task.run()),
            checking: false,
            link,
        });
        reply.send(Ok(())).ok();
    }

    pub(super) async fn taken(&mut self, id: u64, result: Result<Taken, Failure>) {
        let Some(taking) = self.taking.take().filter(|taking| taking.id == id) else {
            log::debug!("a finished answer nobody waits for any more was dropped");
            return;
        };
        match result {
            Ok(taken) => {
                let watcher = over::watch(
                    self.bus.clone(),
                    taken.found.clone(),
                    id,
                    self.events.clone(),
                );
                self.here = Some(Here {
                    device: taking.device,
                    device_name: taking.device_name,
                    key: taking.call.key.clone(),
                    call: taking.call.answered(super::now_s()),
                    address: taking.address,
                    found: taken.found,
                    muted: false,
                    connected: taken.connected,
                    generation: id,
                    watcher: Some(watcher),
                });
            }
            Err(failure) => {
                self.held
                    .noted(&taking.device, &taking.call.key, failure.note());
                self.notice(failure.note(), "").await;
            }
        }
    }

    pub(super) async fn take_lost(&mut self, id: u64) {
        if self.taking.as_ref().is_some_and(|taking| taking.id == id) {
            self.cancel_take(Failure::Unreachable).await;
        }
    }

    pub(super) fn check_taking(&mut self) {
        let Some(taking) = self.taking.as_mut() else {
            return;
        };
        if taking.checking || self.held.has_call(&taking.device) {
            return;
        }
        taking.checking = true;
        let (bus, events) = (self.bus.clone(), self.events.clone());
        let (id, address) = (taking.id, taking.address.clone());
        tokio::spawn(async move {
            let over = matches!(listed(&bus).await, Ok(parts) if !any_call(&parts, &address));
            events.send(Event::TakeChecked { id, over }).ok();
        });
    }

    pub(super) async fn take_checked(&mut self, id: u64, over: bool) {
        let Some(taking) = self.taking.as_mut().filter(|taking| taking.id == id) else {
            return;
        };
        taking.checking = false;
        if over && !self.held.has_call(&taking.device) {
            self.cancel_take(Failure::Gone).await;
        }
    }

    pub(super) async fn here_ended(&mut self, generation: u64, end: End) {
        let Some(here) = self.here.as_ref().filter(|here| here.is(generation)) else {
            return;
        };
        if end == End::SoundMoved {
            let (device, key) = (here.device.clone(), here.key.clone());
            self.held.noted(&device, &key, words::SOUND_MOVED_NOTE);
            self.notice(words::SOUND_MOVED_NOTE, "").await;
        }
        self.release();
    }

    async fn cancel_take(&mut self, failure: Failure) {
        let Some(taking) = self.taking.take() else {
            return;
        };
        taking.handle.abort();
        self.held
            .noted(&taking.device, &taking.call.key, failure.note());
        self.notice(failure.note(), "").await;
        self.drop_later(&taking.device, &taking.address, taking.link.linked());
    }

    async fn hang_up(&mut self) {
        if self.taking.is_some() {
            self.notice(words::TAKING, "").await;
            return;
        }
        let shown = self
            .held
            .shown()
            .map(|(device, call, name)| (device.to_owned(), call.clone(), name.to_owned()));
        let Some((device, call, name)) = shown else {
            self.hang_up_here_or_say_none().await;
            return;
        };
        if self
            .here
            .as_ref()
            .is_some_and(|here| here.device == device && here.key == call.key)
        {
            self.hang_up_here_or_say_none().await;
            return;
        }
        let what = call.hang_up_press();
        let Ok(peer) = device.parse::<PublicKey>() else {
            return;
        };
        let packet = Packet::new(CALL_PRESS, json!({ "key": call.key, "what": what }));
        if self
            .node
            .send(peer, packet.to_bytes())
            .await
            .unwrap_or(false)
        {
            self.presses.sent(&device, &call.key, what);
            return;
        }
        let title = format!("{name} isn't connected");
        self.notice(&title, "Use the phone for this call.").await;
    }

    async fn hang_up_here_or_say_none(&self) {
        let Some(here) = &self.here else {
            self.notice(words::NO_CALL, "").await;
            return;
        };
        if let Err(error) = hands_free::hang_up_call(&self.bus, &here.found).await {
            log::warn!("the hands-free call was not hung up: {error}");
            self.notice(&words::not_hung_up(&here.device_name), "")
                .await;
        }
    }

    fn mute(&self, on: bool) {
        let Some(here) = &self.here else {
            return;
        };
        let (address, generation, events) =
            (here.address.clone(), here.generation, self.events.clone());
        tokio::spawn(async move {
            let result = uplink::set_muted(&address, on)
                .await
                .map_err(|error| error.to_string());
            events
                .send(Event::Muted {
                    generation,
                    on,
                    result,
                })
                .ok();
        });
    }

    pub(super) async fn muted(&mut self, generation: u64, on: bool, result: Result<(), String>) {
        let Some(here) = self.here.as_mut().filter(|here| here.is(generation)) else {
            return;
        };
        match result {
            Ok(()) => here.muted = on,
            Err(error) => {
                log::warn!(
                    "the laptop's mic was not {}: {error}",
                    if on { "muted" } else { "unmuted" }
                );
                self.notice(words::NOT_MUTED, "").await;
            }
        }
    }

    pub(super) fn release(&mut self) {
        let Some(here) = self.here.take() else {
            return;
        };
        let (device, address, connected) =
            (here.device.clone(), here.address.clone(), here.connected);
        drop(here);
        self.drop_later(&device, &address, connected);
    }

    fn drop_later(&mut self, device: &str, address: &str, disconnect: bool) {
        let Some(route) = self.bluetooth.clone() else {
            return;
        };
        let previous = self.releasing.take();
        let (device, address) = (device.to_owned(), address.to_owned());
        self.releasing = Some(tokio::spawn(async move {
            if let Some(previous) = previous {
                previous.await.ok();
            }
            hands_free::drop_link(&route, &device, &address, disconnect).await;
        }));
    }

    pub(super) async fn stop(&mut self) {
        if let Some(taking) = self.taking.take() {
            taking.handle.abort();
            self.drop_later(&taking.device, &taking.address, taking.link.linked());
        }
        if let Some(here) = self.here.take() {
            if let Err(error) = transport::set_reject(&self.bus, &here.found.gateway, true).await {
                log::warn!("{error}");
            }
            if let Some(route) = &self.bluetooth {
                let previous = self.releasing.take();
                if let Some(previous) = previous {
                    previous.await.ok();
                }
                hands_free::drop_link(route, &here.device, &here.address, true).await;
            }
        }
        if let Some(releasing) = self.releasing.take() {
            releasing.await.ok();
        }
    }
}

struct Take {
    bus: Connection,
    events: Events,
    route: BluetoothRoute,
    device: String,
    address: String,
    number: String,
    link: Arc<Link>,
    previous: Option<JoinHandle<()>>,
    id: u64,
}

struct Lost {
    id: u64,
    events: Events,
    armed: bool,
}

impl Drop for Lost {
    fn drop(&mut self) {
        if self.armed {
            self.events.send(Event::TakeLost(self.id)).ok();
        }
    }
}

impl Take {
    async fn run(self) {
        let mut lost = Lost {
            id: self.id,
            events: self.events.clone(),
            armed: true,
        };
        if let Some(previous) = self.previous {
            time::timeout(PREVIOUS_LIMIT, previous).await.ok();
        }
        let whose = hands_free::Whose {
            device: &self.device,
            address: &self.address,
            number: &self.number,
        };
        let result = hands_free::take(&self.bus, &self.route, &whose, &self.link).await;
        lost.armed = false;
        self.events
            .send(Event::Taken {
                id: self.id,
                result,
            })
            .ok();
    }
}
