use std::collections::BTreeMap;
use std::mem;

use mars_ext::Core;
use mars_ext::Event;
use mars_ext::Events;
use mars_ext::Failure;
use mars_ext::util::sleep_until;
use serde_json::Map;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::accessory::Accessory;
use super::attempt::LinkEvent;
use super::bluez::BluezEvent;
use super::bluez::BluezLeft;
use super::device::Device;
use super::device::Links;
use super::device::NotSent;
use super::transport::Boundary;
use super::transport::Leaving;
use super::transport::Stack;
use super::transport::Transport;

const DEVICES_TOPIC: &str = "bluetooth.devices";

type Handle<A> = <<A as Accessory>::Transport as Transport>::Handle;
type Message<A> = <<A as Accessory>::Transport as Transport>::Message;

pub struct Watcher<A: Accessory, B: Boundary<A::Transport>> {
    core: Core,
    links: Links<B::Stack, A::Transport>,
    devices: BTreeMap<String, Device<A>>,
    link_events: UnboundedReceiver<LinkEvent<A::Transport>>,
    bluez_events: UnboundedReceiver<BluezEvent<Handle<A>>>,
    published: Option<Value>,
    told: BTreeMap<String, Value>,
    shown: bool,
}

impl From<NotSent> for Failure {
    fn from(not_sent: NotSent) -> Failure {
        let code = match not_sent {
            NotSent::Forbidden(_) => "internal",
            NotSent::NoLink => "unavailable",
            NotSent::StreamBroke(_) => "failed",
            NotSent::Refused(_) => "denied",
            NotSent::TookNothing(_) => "timeout",
        };
        Failure::new(code, not_sent.to_string())
    }
}

impl<A: Accessory, B: Boundary<A::Transport>> Watcher<A, B> {
    #[must_use]
    pub fn over(
        core: Core,
        bluez: B,
        bluez_events: UnboundedReceiver<BluezEvent<Handle<A>>>,
    ) -> Watcher<A, B> {
        let (events, link_events) = mpsc::unbounded_channel();
        Watcher {
            core,
            links: Links::new(bluez.stack(), events),
            devices: BTreeMap::new(),
            link_events,
            bluez_events,
            published: None,
            told: BTreeMap::new(),
            shown: false,
        }
    }

    pub async fn run(mut self, mut events: Events) -> anyhow::Result<()> {
        loop {
            let deadlines = self
                .devices
                .values()
                .flat_map(|entry| [entry.accessory.next_deadline(), entry.wake_at()]);
            let next_deadline = deadlines.flatten().min();
            tokio::select! {
                event = events.next() => match event {
                    Some(event) => self.took(event).await,
                    None => break,
                },
                Some(event) = self.link_events.recv() => self.link_changed(event).await,
                Some(event) = self.bluez_events.recv() => self.bluez_changed(event).await?,
                () = sleep_until(next_deadline) => self.deadline_passed(Instant::now()).await,
            }
        }
        self.leave().await;
        Ok(())
    }

    async fn took(&mut self, event: Event) {
        match event {
            Event::Call { id, op, args } => self.called(id, &op, &args).await,
            Event::Topic { topic, value } if topic == DEVICES_TOPIC => {
                self.rows_changed(&value).await;
            }
            Event::Shown(surfaces) => self.surfaces_shown(&surfaces).await,
            Event::Topic { topic, value } => self.told(topic, value).await,
            Event::Hook { .. } => {}
        }
    }

    async fn told(&mut self, topic: String, value: Value) {
        for (device, entry) in &mut self.devices {
            entry.accessory.told(&topic, &value);
            if entry.is_followed() {
                ask(self.links.bluez(), device, entry).await;
            }
        }
        self.told.insert(topic, value);
        self.publish();
    }

    async fn surfaces_shown(&mut self, surfaces: &[String]) {
        let was_shown = mem::replace(&mut self.shown, !surfaces.is_empty());
        if was_shown || !self.shown {
            return;
        }
        for (device, entry) in &mut self.devices {
            if entry.is_followed() {
                entry.accessory.page_shown();
                ask(self.links.bluez(), device, entry).await;
            }
        }
        self.publish();
    }

    async fn rows_changed(&mut self, rows: &Value) {
        let connected = connected_rows(rows);
        let known = self.devices.keys();
        let gone: Vec<String> = known
            .filter(|device| !connected.contains_key(*device))
            .cloned()
            .collect();
        for device in gone {
            let Some(mut entry) = self.devices.remove(&device) else {
                continue;
            };
            entry.close();
            self.links.let_go(&device, &entry, Leaving::RowGone).await;
        }
        for (device, product) in connected {
            if self.devices.contains_key(&device) {
                continue;
            }
            let mut entry = self.links.connect::<A>(&device, &product);
            for (topic, value) in &self.told {
                entry.accessory.told(topic, value);
            }
            self.devices.insert(device, entry);
        }
        self.publish();
    }

    async fn deadline_passed(&mut self, now: Instant) {
        for (device, entry) in &mut self.devices {
            if entry.accessory.begin_retry_if_due(now) {
                self.links.open(device, entry);
            }
            if entry.wake_at().is_some_and(|at| at <= now) {
                entry.woke(now);
                if entry.accessory.wants_a_link() {
                    ask(self.links.bluez(), device, entry).await;
                } else {
                    entry.close();
                    let leaving = Leaving::NotWanted;
                    self.links.let_go(device, entry, leaving).await;
                }
            }
        }
        self.publish();
    }

    async fn bluez_changed(&mut self, event: BluezEvent<Handle<A>>) -> Result<(), BluezLeft> {
        match event {
            BluezEvent::Opened { device, socket } => self.opened(&device, socket).await,
            BluezEvent::DisconnectAsked { device } => {
                if let Some(entry) = self.devices.get_mut(&device) {
                    entry.disconnect();
                }
            }
            BluezEvent::Left(why) => return Err(why),
        }
        self.publish();
        Ok(())
    }

    fn publish(&mut self) {
        let views: Map<String, Value> = self
            .devices
            .iter()
            .map(|(device, entry)| (device.clone(), entry.accessory.view()))
            .collect();
        let views = Value::Object(views);
        if self.published.as_ref() != Some(&views) {
            self.core.publish(A::TOPIC, views.clone());
            self.published = Some(views);
        }
    }

    async fn leave(mut self) {
        for (device, entry) in &self.devices {
            let link_wanted = entry.accessory.wants_a_link();
            let leaving = Leaving::Stopped { link_wanted };
            self.links.let_go(device, entry, leaving).await;
        }
        self.devices.clear();
        self.links.stop().await;
    }
}

async fn ask<A, B>(bluez: &B, device: &str, entry: &mut Device<A>)
where
    A: Accessory,
    B: Stack<A::Transport>,
{
    if let Err(not_sent) = entry.ask(bluez).await {
        log::info!("{device}: asking the accessory what no verb asked for: {not_sent}");
    }
}

fn is_reachable(row: &Value) -> bool {
    ["connected", "wired"]
        .into_iter()
        .any(|way| row[way].as_bool() == Some(true))
}

fn connected_rows(rows: &Value) -> BTreeMap<String, String> {
    let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    let connected = rows.iter().filter(|row| is_reachable(row));
    connected
        .filter_map(|row| {
            let product = row["product"]["id"].as_str().unwrap_or_default();
            Some((row["id"].as_str()?.to_string(), product.to_string()))
        })
        .collect()
}

mod link_events;
#[cfg(test)]
mod tests;
mod verbs;
