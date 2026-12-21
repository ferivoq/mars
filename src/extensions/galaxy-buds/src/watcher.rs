use std::collections::BTreeMap;
use std::os::fd::OwnedFd;

use anyhow::Context;
use mars_ext::Core;
use mars_ext::Event;
use mars_ext::Events;
use mars_ext::Failure;
use mars_ext::util::sleep_until;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::bluez::Bluetooth;
use super::bluez::Bluez;
use super::bluez::BluezLeft;
use super::buds::Control;
use super::buds::Refused;
use super::buds::Retry;
use super::device::Device;
use super::device::Links;
use super::device::NotSent;
use super::link::Attempt;
use super::link::LinkEvent;
use super::message::Request;

const DEVICES_TOPIC: &str = "bluetooth.devices";
const BUDS_TOPIC: &str = "buds";

pub(super) struct Watcher<B> {
    core: Core,
    links: Links<B>,
    devices: BTreeMap<String, Device>,
    link_events: UnboundedReceiver<LinkEvent>,
    published: Option<Value>,
}

impl From<Refused> for Failure {
    fn from(refused: Refused) -> Failure {
        let code = match refused {
            Refused::NotReady | Refused::NotReported(_) => "unavailable",
            Refused::UnsupportedModel | Refused::NotOnThisModel(_) | Refused::BadValue { .. } => {
                "bad_request"
            }
        };
        Failure::new(code, refused.to_string())
    }
}

impl From<NotSent> for Failure {
    fn from(not_sent: NotSent) -> Failure {
        let code = match not_sent {
            NotSent::Forbidden(_) => "internal",
            NotSent::NoLink => "unavailable",
            NotSent::StreamBroke(_) => "failed",
            NotSent::TookNothing => "timeout",
        };
        Failure::new(code, not_sent.to_string())
    }
}

impl Watcher<Bluez> {
    pub(super) async fn new(core: Core) -> anyhow::Result<Watcher<Bluez>> {
        let (events, link_events) = mpsc::unbounded_channel();
        let bluez = Bluez::with_profile(events.clone())
            .await
            .context("registering the earbuds' profile with BlueZ")?;
        Ok(Watcher {
            core,
            links: Links::new(bluez, events),
            devices: BTreeMap::new(),
            link_events,
            published: None,
        })
    }
}

impl<B: Bluetooth> Watcher<B> {
    pub(super) async fn run(mut self, mut events: Events) -> anyhow::Result<()> {
        loop {
            let deadlines = self.devices.values();
            let next_deadline = deadlines
                .filter_map(|entry| entry.buds.next_deadline())
                .min();
            tokio::select! {
                event = events.next() => match event {
                    Some(event) => self.took(event).await,
                    None => break,
                },
                Some(event) = self.link_events.recv() => self.link_changed(event).await?,
                () = sleep_until(next_deadline) => self.deadline_passed(Instant::now()),
            }
        }
        self.leave().await;
        Ok(())
    }

    async fn took(&mut self, event: Event) {
        match event {
            Event::Call { id, op, args } => self.called(id, &op, &args).await,
            Event::Topic { topic, value } if topic == DEVICES_TOPIC => self.rows_changed(&value),
            Event::Topic { .. } | Event::Hook { .. } | Event::Shown(_) => {}
        }
    }

    fn rows_changed(&mut self, rows: &Value) {
        let connected = connected_buds(rows);
        self.devices
            .retain(|device, _| connected.contains_key(device));
        for (device, product) in connected {
            if self.devices.contains_key(&device) {
                continue;
            }
            let entry = self.links.connect(&device, product);
            self.devices.insert(device, entry);
        }
        self.publish();
    }

    fn deadline_passed(&mut self, now: Instant) {
        for (device, entry) in &mut self.devices {
            if entry.buds.begin_retry_if_due(now) {
                self.links.open(device, entry);
            }
        }
        self.publish();
    }

    async fn link_changed(&mut self, event: LinkEvent) -> Result<(), BluezLeft> {
        match event {
            LinkEvent::Identified { attempt, model } => {
                if let Some(entry) = self.current(&attempt) {
                    entry.buds.identified(model);
                }
            }
            LinkEvent::NotOpened { attempt, why } => {
                if self.current(&attempt).is_some() {
                    log::warn!("{}: no link to the earbuds: {why}", attempt.device);
                    self.link_ended(&attempt.device);
                }
            }
            LinkEvent::Heard { attempt, frame } => {
                if let Some(entry) = self.current(&attempt) {
                    entry.buds.received(&frame);
                    if let Err(not_sent) = entry.ask_details().await {
                        let device = &attempt.device;
                        log::info!("{device}: asking the earbuds about themselves: {not_sent}");
                    }
                }
            }
            LinkEvent::Closed { attempt } => {
                if self.current(&attempt).is_some() {
                    self.link_ended(&attempt.device);
                }
            }
            LinkEvent::Opened { device, socket } => self.opened(&device, socket),
            LinkEvent::DisconnectAsked { device } => {
                if let Some(entry) = self.devices.get_mut(&device) {
                    entry.disconnect();
                }
            }
            LinkEvent::BluezLeft(why) => return Err(why),
        }
        self.publish();
        Ok(())
    }

    fn current(&mut self, attempt: &Attempt) -> Option<&mut Device> {
        self.devices
            .get_mut(&attempt.device)
            .filter(|entry| entry.is_on(attempt))
    }

    fn opened(&mut self, device: &str, socket: OwnedFd) {
        let Some(entry) = self.devices.get_mut(device) else {
            return;
        };
        if !entry.buds.keep_arriving_socket() {
            return;
        }
        if let Err(error) = self.links.follow(device, entry, socket) {
            log::warn!("{device}: the socket BlueZ handed over can't be followed: {error}");
            self.link_ended(device);
        }
    }

    fn link_ended(&mut self, device: &str) {
        if let Some(entry) = self.devices.get_mut(device) {
            entry.end_link(Instant::now());
        }
    }

    async fn called(&mut self, call: u64, op: &str, args: &Value) {
        let outcome = match op {
            "set" => self.set(args).await,
            "ring" => self.ring(args).await,
            "retry" => self.retry(args),
            _ => Err(Failure::new("unknown", format!("no command {op}"))),
        };
        self.core.reply(call, outcome.map(|()| done()));
        self.publish();
    }

    async fn set(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let word = text(args, "control")?;
        let control = Control::from_word(word)
            .ok_or_else(|| Failure::new("bad_request", format!("no control {word}")))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let request = self.entry(device)?.buds.set_request(control, value)?;
        self.send(device, request).await
    }

    async fn ring(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let on = args.get("on").and_then(Value::as_bool);
        let on = on.ok_or_else(|| Failure::new("bad_request", "on: true or false"))?;
        let request = self.entry(device)?.buds.ring_request(on)?;
        self.send(device, request).await
    }

    fn retry(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let entry = self.devices.get_mut(device);
        let entry = entry.ok_or_else(|| no_earbuds(device))?;
        if entry.buds.retry()? == Retry::Begun {
            self.links.open(device, entry);
        }
        Ok(())
    }

    fn entry(&mut self, device: &str) -> Result<&mut Device, Failure> {
        let entry = self.devices.get_mut(device);
        entry.ok_or_else(|| no_earbuds(device))
    }

    async fn send(&mut self, device: &str, request: Request) -> Result<(), Failure> {
        let entry = self.entry(device)?;
        log::debug!("{device}: sending {request:?}");
        entry.send(request).await.map_err(Failure::from)
    }

    fn publish(&mut self) {
        let views: Map<String, Value> = self
            .devices
            .iter()
            .map(|(device, entry)| (device.clone(), entry.buds.view()))
            .collect();
        let views = Value::Object(views);
        if self.published.as_ref() != Some(&views) {
            self.core.publish(BUDS_TOPIC, views.clone());
            self.published = Some(views);
        }
    }

    async fn leave(mut self) {
        for (device, entry) in &self.devices {
            if !entry.buds.wants_a_link() {
                continue;
            }
            if let Err(error) = self.links.bluez().disconnect_profile(device).await {
                log::info!("{device}: ending the link to the earbuds: {error}");
            }
        }
        self.devices.clear();
        if let Err(error) = self.links.bluez().unregister_profile().await {
            log::warn!("unregistering the earbuds' profile: {error}");
        }
    }
}

fn connected_buds(rows: &Value) -> BTreeMap<String, String> {
    let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    let connected = rows
        .iter()
        .filter(|row| row["connected"].as_bool() == Some(true));
    connected
        .filter_map(|row| {
            let product = row["product"]["id"].as_str().unwrap_or_default();
            Some((row["id"].as_str()?.to_string(), product.to_string()))
        })
        .collect()
}

fn text<'args>(args: &'args Value, key: &str) -> Result<&'args str, Failure> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::new("bad_request", format!("{key}: text")))
}

fn done() -> Value {
    json!({"ok": true})
}

fn no_earbuds(device: &str) -> Failure {
    Failure::new("not_found", format!("no earbuds at {device}"))
}

#[cfg(test)]
mod tests;
