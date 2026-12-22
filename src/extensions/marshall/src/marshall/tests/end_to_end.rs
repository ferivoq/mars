use std::collections::BTreeMap;
use std::time::Duration;

use mars_ext::Failure;
use mars_ext::wire::FromExtension;
use mars_ext::wire::ToExtension;
use mars_ext_accessory::FakeLe;
use mars_ext_accessory::Watcher;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::time;

use super::*;

mod scripts;

const DEVICE: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_01";
const LE_OBJECT: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_02";
const OTHER_OBJECT: &str = "/org/bluez/hci0/dev_5A_00_00_00_00_03";
const PAGE: &str = "ext.marshall.page";
const COMPANY: u16 = 0x065a;
const SCRIPT_WITHIN: Duration = Duration::from_mins(10);
const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(10);

struct CoreEnd {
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
            assert_eq!(topic, Marshall::TOPIC);
            self.topic.clone_from(value);
        }
        message
    }

    async fn connected(&mut self) {
        let topic = "bluetooth.devices".to_string();
        let value = json!([{
            "id": DEVICE,
            "connected": true,
            "product": {"id": "marshall-small-speaker", "extension": "marshall"},
        }]);
        self.send(&ToExtension::Topic { topic, value }).await;
    }

    async fn shows(&mut self, surfaces: &[&str]) {
        let body = json!({"shown": surfaces});
        self.send(&ToExtension::Tell { body }).await;
    }

    async fn call(&mut self, op: &str, args: Value) -> Result<Value, Failure> {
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

    async fn set(&mut self, control: &str, value: &Value) -> Result<Value, Failure> {
        let args = json!({"device": DEVICE, "control": control, "value": value});
        self.call("set", args).await
    }

    async fn view_where(&mut self, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            if let Some(view) = self.topic.get(DEVICE)
                && wanted(view)
            {
                return view.clone();
            }
            self.heard().await;
        }
    }

    async fn link_became(&mut self, word: &str) -> Value {
        self.view_where(|view| view["link"] == word).await
    }
}

fn equipped(mut le: FakeLe, parts: &[Part]) -> FakeLe {
    for part in parts {
        let words = [('r', "read"), ('w', "write"), ('n', "notify")];
        let words = words
            .iter()
            .filter(|(letter, _)| part.flags.contains(*letter));
        let words: Vec<&str> = words.map(|(_, word)| *word).collect();
        le = le.with_characteristic(part.uuid, &words.join(" "), part.value.unwrap_or_default());
        if part.value.is_none() {
            le = le.failing_reads_of(part.uuid);
        }
    }
    le
}

fn times(le: &FakeLe, call: &str) -> usize {
    le.asked().iter().filter(|asked| *asked == call).count()
}

fn reads(le: &FakeLe) -> Vec<String> {
    let asked = le.asked();
    let reads = asked
        .iter()
        .filter_map(|asked| asked.strip_prefix("ReadValue "));
    reads.map(str::to_string).collect()
}

fn advert(address: [u8; 6]) -> BTreeMap<u16, Vec<u8>> {
    let mut data = vec![14, 1];
    data.extend(address);
    data.push(1);
    BTreeMap::from([(COMPANY, data)])
}

async fn until(done: impl Fn() -> bool) {
    while !done() {
        time::sleep(LOOK_AGAIN_AFTER).await;
    }
}

async fn run_while(le: &FakeLe, script: impl AsyncFnOnce(CoreEnd)) {
    let (ours, theirs) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (_bluez_events, heard) = mpsc::unbounded_channel();
    let watcher = Watcher::<Marshall, FakeLe>::over(core, le.clone(), heard);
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
