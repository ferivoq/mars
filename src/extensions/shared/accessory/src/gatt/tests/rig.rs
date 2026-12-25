use std::time::Duration;

use mars_ext::Failure;
use mars_ext::wire::FromExtension;
use mars_ext::wire::ToExtension;
use serde_json::Value;
use serde_json::json;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::time;

use super::speaker::LEVEL;
use super::speaker::Speaker;
use super::speaker::TONE;
use crate::Accessory;
use crate::FakeLe;
use crate::Watcher;

pub(super) const DEVICE: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_01";
pub(super) const LE_OBJECT: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_02";
pub(super) const OTHER_DEVICE: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_07";
pub(super) const OTHER_OBJECT: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_03";
const SCRIPT_WITHIN: Duration = Duration::from_mins(10);
const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(10);

pub(super) struct CoreEnd {
    stream: BufReader<UnixStream>,
    topic: Value,
    calls: u64,
}

impl CoreEnd {
    async fn send(&mut self, message: &ToExtension) {
        let written = self.stream.get_mut().write_all(&message.encode()).await;
        written.expect("a line to the extension");
    }

    async fn heard(&mut self) -> FromExtension {
        let mut line = String::new();
        let read = self.stream.read_line(&mut line).await;
        read.expect("a line from the extension");
        let message = FromExtension::decode(line.as_bytes()).expect("a message");
        if let FromExtension::Publish { topic, value } = &message {
            assert_eq!(topic, Speaker::TOPIC);
            self.topic.clone_from(value);
        }
        message
    }

    pub(super) async fn rows(&mut self, rows: Value) {
        let topic = "bluetooth.devices".to_string();
        self.send(&ToExtension::Topic { topic, value: rows }).await;
    }

    pub(super) async fn shown(&mut self) {
        let body = json!({"shown": ["ext.test.page"]});
        self.send(&ToExtension::Tell { body }).await;
    }

    pub(super) async fn connected(&mut self) {
        self.rows(row(true)).await;
    }

    pub(super) async fn call(&mut self, op: &str, args: Value) -> Result<Value, Failure> {
        self.calls += 1;
        let call = ToExtension::Call {
            id: self.calls,
            op: op.to_string(),
            args,
        };
        self.send(&call).await;
        loop {
            match self.heard().await {
                FromExtension::Done { body, .. } => return Ok(body),
                FromExtension::Failed { code, msg, .. } => return Err(Failure { code, msg }),
                FromExtension::Note { .. }
                | FromExtension::Call { .. }
                | FromExtension::Publish { .. } => {}
            }
        }
    }

    pub(super) async fn set(&mut self, control: &str, value: u8) -> Result<Value, Failure> {
        let args = json!({"device": DEVICE, "control": control, "value": value});
        self.call("set", args).await
    }

    pub(super) async fn verb(&mut self, op: &str) -> Result<Value, Failure> {
        self.call(op, json!({"device": DEVICE})).await
    }

    pub(super) async fn view_where(&mut self, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            if let Some(view) = self.topic.get(DEVICE)
                && wanted(view)
            {
                return view.clone();
            }
            self.heard().await;
        }
    }

    pub(super) async fn link_became(&mut self, word: &str) -> Value {
        self.view_where(|view| view["link"] == word).await
    }

    pub(super) async fn all_read(&mut self) -> Value {
        self.view_where(|view| view["tone"] == 1 && view["level"] == 50)
            .await
    }

    pub(super) async fn topic_emptied(&mut self) {
        while self.topic != json!({}) {
            self.heard().await;
        }
    }
}

pub(super) fn row(connected: bool) -> Value {
    json!([{
        "id": DEVICE,
        "connected": connected,
        "product": {"id": "test-speaker", "extension": "test"},
    }])
}

pub(super) fn equipped(le: FakeLe) -> FakeLe {
    le.with_characteristic(TONE, "read write", &[1])
        .with_characteristic(LEVEL, "read notify", &[50])
}

pub(super) fn times(le: &FakeLe, call: &str) -> usize {
    le.asked().iter().filter(|asked| *asked == call).count()
}

pub(super) async fn until(done: impl Fn() -> bool) {
    while !done() {
        time::sleep(LOOK_AGAIN_AFTER).await;
    }
}

pub(super) async fn run_while(le: &FakeLe, script: impl AsyncFnOnce(CoreEnd)) {
    let (ours, theirs) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (_bluez_events, heard) = mpsc::unbounded_channel();
    let watcher = Watcher::<Speaker, FakeLe>::over(core, le.clone(), heard);
    let core_end = CoreEnd {
        stream: BufReader::new(theirs),
        topic: Value::Null,
        calls: 0,
    };
    let both = async { tokio::join!(watcher.run(events), script(core_end)) };
    let ended = time::timeout(SCRIPT_WITHIN, both).await;
    let (ran, ()) = ended.expect("a script that ends");
    ran.expect("a run that ends cleanly");
}
