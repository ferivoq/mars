use mars_ext::Failure;
use serde_json::Value;
use serde_json::json;

use super::Watcher;
use super::ask;
use crate::accessory::Accessory;
use crate::accessory::Taken;
use crate::device::Device;
use crate::device::NotSent;
use crate::link::Retry;
use crate::transport::Boundary;

impl<A: Accessory, B: Boundary<A::Transport>> Watcher<A, B> {
    pub(super) async fn called(&mut self, call: u64, op: &str, args: &Value) {
        let outcome = match op {
            "set" => self.set(args).await,
            "ring" => self.ring(args).await,
            "retry" => self.retry(args),
            "set_up" => self.set_up(args),
            _ => Err(Failure::new("unknown", format!("no command {op}"))),
        };
        self.core.reply(call, outcome.map(|()| done()));
        self.publish();
    }

    async fn set(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let word = text(args, "control")?;
        let control = A::control(word)
            .ok_or_else(|| Failure::new("bad_request", format!("no control {word}")))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let taken = self.entry(device)?.accessory.take_set(control, value)?;
        match taken {
            Taken::Write(request) => self.send(device, request).await,
            Taken::Held => {
                let entry = self.devices.get_mut(device);
                let entry = entry.ok_or_else(|| no_accessory(device))?;
                ask(self.links.bluez(), device, entry).await;
                Ok(())
            }
        }
    }

    async fn ring(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let on = args.get("on").and_then(Value::as_bool);
        let on = on.ok_or_else(|| Failure::new("bad_request", "on: true or false"))?;
        let request = self.entry(device)?.accessory.ring_request(on)?;
        self.send(device, request).await
    }

    fn retry(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let entry = self.devices.get_mut(device);
        let entry = entry.ok_or_else(|| no_accessory(device))?;
        if entry.accessory.retry()? == Retry::Begun {
            self.links.open(device, entry);
        }
        Ok(())
    }

    fn set_up(&mut self, args: &Value) -> Result<(), Failure> {
        let device = text(args, "device")?;
        let entry = self.devices.get_mut(device);
        let entry = entry.ok_or_else(|| no_accessory(device))?;
        if entry.accessory.begin_set_up()? == Retry::Begun {
            entry.close();
            self.links.set_up(device, A::LINKED_BY);
        }
        Ok(())
    }

    fn entry(&mut self, device: &str) -> Result<&mut Device<A>, Failure> {
        let entry = self.devices.get_mut(device);
        entry.ok_or_else(|| no_accessory(device))
    }

    async fn send(&mut self, device: &str, request: A::Request) -> Result<(), Failure> {
        let entry = self.devices.get_mut(device);
        let entry = entry.ok_or_else(|| no_accessory(device))?;
        log::debug!("{device}: sending {request:?}");
        let sent = entry.send(self.links.bluez(), request).await;
        if matches!(sent, Ok(()) | Err(NotSent::TookNothing(_))) {
            ask(self.links.bluez(), device, entry).await;
        }
        Ok(sent?)
    }
}

fn text<'args>(args: &'args Value, key: &str) -> Result<&'args str, Failure> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::new("bad_request", format!("{key}: text")))
}

fn done() -> Value {
    json!({"ok": true})
}

fn no_accessory(device: &str) -> Failure {
    Failure::new("not_found", format!("no accessory at {device}"))
}
