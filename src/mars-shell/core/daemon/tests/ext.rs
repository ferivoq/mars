#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use common::Core;
use common::eventually;
use common::snap;
use mars_core_proto::Role;
use mars_core_proto::client::Client;
use mars_core_proto::extension::{FromExtension, ToExtension};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);

const MANIFEST: &str = r#"
name = "Probe"
wake = "while-on"
commands = ["ping"]

[topics]
status = "state"
items = "list"

[uses]
commands = ["test.get", "test.caller"]

[bar]
item = "ProbeItem.qml"
run = "start"

[panel]
file = "Probe.qml"
"#;

struct Folders {
    prefix: PathBuf,
    runtime: PathBuf,
}

impl Folders {
    fn extension(&self) -> PathBuf {
        self.prefix.join("share/mars/extensions/probe")
    }
}

fn folders(name: &str) -> Folders {
    let root = std::env::temp_dir().join(format!("mars-core-ext-{}-{name}", std::process::id()));
    common::remove_dir_if_present(&root);
    let extension = root.join("prefix/share/mars/extensions/probe");
    fs::create_dir_all(&extension).unwrap();
    fs::write(extension.join("manifest.toml"), MANIFEST).unwrap();
    let runtime = root.join("run");
    fs::create_dir_all(runtime.join("mars-ext")).unwrap();
    Folders {
        prefix: root.join("prefix"),
        runtime,
    }
}

struct Extension {
    lines: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Extension {
    fn accepted(listener: &UnixListener) -> Extension {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        Extension {
            writer: stream.try_clone().unwrap(),
            lines: BufReader::new(stream),
        }
    }

    fn heard(&mut self) -> ToExtension {
        let mut line = String::new();
        self.lines.read_line(&mut line).unwrap();
        ToExtension::decode(line.as_bytes()).unwrap_or_else(|| panic!("no message: {line:?}"))
    }

    fn say(&mut self, message: &FromExtension) {
        self.writer.write_all(&message.encode()).unwrap();
    }
}

fn started(folders: &Folders) -> (Core, UnixListener) {
    started_with(folders, "ext,test")
}

fn started_with(folders: &Folders, modules: &str) -> (Core, UnixListener) {
    let listener = UnixListener::bind(folders.runtime.join("mars-ext/probe.sock")).unwrap();
    let core = Core::start_with(
        &["--modules", modules],
        &[
            ("MARS_PREFIX", folders.prefix.to_str().unwrap()),
            ("XDG_RUNTIME_DIR", folders.runtime.to_str().unwrap()),
        ],
    );
    (core, listener)
}

fn call(socket: &Path, verb: &str) -> Result<Value, String> {
    let mut client = Client::connect(socket, Role::Ctl).unwrap();
    client
        .call(verb, json!({}))
        .unwrap()
        .map_err(|error| error.code)
}

#[test]
fn an_extension_publishes_its_own_topics_and_answers_its_own_commands() {
    let folders = folders("publish");
    let (core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    assert_eq!(
        extension.heard(),
        ToExtension::Tell {
            body: json!({"shown": []})
        }
    );
    extension.say(&FromExtension::Publish {
        topic: "status".into(),
        value: json!({"working": 2}),
    });
    extension.say(&FromExtension::Publish {
        topic: "items".into(),
        value: json!([{"id": "a"}]),
    });
    assert_eq!(
        snap(&core.socket(), "ext.probe.status"),
        json!({"working": 2})
    );
    assert_eq!(
        snap(&core.socket(), "ext.probe.items"),
        json!([{"id": "a"}])
    );
    let socket = core.socket();
    let caller = thread::spawn(move || call(&socket, "ext.probe.ping"));
    let ToExtension::Call { id, op, .. } = extension.heard() else {
        panic!("a call for the extension");
    };
    assert_eq!(op, "ping");
    extension.say(&FromExtension::Done {
        id,
        body: json!({"pong": true}),
    });
    assert_eq!(caller.join().unwrap(), Ok(json!({"pong": true})));
}

#[test]
fn core_refuses_what_the_manifest_doesnt_name() {
    let folders = folders("refuse");
    let (core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    extension.heard();
    assert_eq!(
        call(&core.socket(), "ext.probe.forget"),
        Err("unknown".into())
    );
    assert_eq!(
        call(&core.socket(), "ext.other.ping"),
        Err("unknown".into())
    );
    extension.say(&FromExtension::Call {
        id: 7,
        op: "test2.get".into(),
        args: json!({}),
    });
    let ToExtension::Failed { id, code, .. } = extension.heard() else {
        panic!("a refusal");
    };
    assert_eq!((id, code.as_str()), (7, "denied"));
    extension.say(&FromExtension::Call {
        id: 8,
        op: "test.get".into(),
        args: json!({}),
    });
    let ToExtension::Done { id, body } = extension.heard() else {
        panic!("test.get's answer");
    };
    assert_eq!(id, 8);
    assert!(body.get("seen").is_some(), "{body}");
    extension.say(&FromExtension::Publish {
        topic: "secret".into(),
        value: json!({"x": 1}),
    });
    extension.say(&FromExtension::Publish {
        topic: "status".into(),
        value: json!(["not", "a", "state"]),
    });
    extension.say(&FromExtension::Publish {
        topic: "status".into(),
        value: json!({"after": true}),
    });
    assert_eq!(
        snap(&core.socket(), "ext.probe.status"),
        json!({"after": true})
    );
}

#[test]
fn a_while_on_extension_is_connected_again_when_it_stops() {
    let folders = folders("again");
    let (core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    extension.heard();
    drop(extension);
    let mut again = Extension::accepted(&listener);
    again.heard();
    again.say(&FromExtension::Publish {
        topic: "status".into(),
        value: json!({"second": true}),
    });
    eventually(WAIT, || {
        snap(&core.socket(), "ext.probe.status") == json!({"second": true})
    });
}

#[test]
fn an_extensions_bar_item_and_panel_are_published_and_its_item_joins_the_bar() {
    let folders = folders("bar");
    let (core, _listener) = started_with(&folders, "ext,bar,test");
    let installed = snap(&core.socket(), "ext");
    let extension = folders.extension();
    assert_eq!(
        installed,
        json!({"installed": [{
            "id": "probe",
            "surface": "ext.probe",
            "name": "Probe",
            "bar": {"file": extension.join("ProbeItem.qml"), "run": "start"},
            "panel": extension.join("Probe.qml"),
        }]})
    );
    let bar = snap(&core.socket(), "bar");
    assert_eq!(bar["items"]["start"][0], json!("ext.probe"));
    assert_eq!(bar["moved"], json!(false));
}

#[test]
fn an_extension_hears_only_its_own_surfaces_shown() {
    let folders = folders("shown");
    let (core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    extension.heard();
    let mut ui = Client::connect(&core.socket(), Role::Ui).unwrap();
    ui.call(
        "ui.shown",
        json!({"surfaces": ["bar", "probe", "ext.probe", "ext.probe.detail", "ext.probes"]}),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        extension.heard(),
        ToExtension::Tell {
            body: json!({"shown": ["ext.probe", "ext.probe.detail"]})
        }
    );
}

#[test]
fn a_core_call_with_args_that_arent_an_object_is_refused() {
    let folders = folders("args");
    let (_core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    extension.heard();
    extension.say(&FromExtension::Call {
        id: 3,
        op: "test.get".into(),
        args: Value::Null,
    });
    let ToExtension::Failed { id, code, .. } = extension.heard() else {
        panic!("a refusal");
    };
    assert_eq!((id, code.as_str()), (3, "bad_request"));
}

#[test]
fn an_extensions_core_call_comes_from_a_ctl_client_of_its_own() {
    let folders = folders("caller");
    let (_core, listener) = started(&folders);
    let mut extension = Extension::accepted(&listener);
    extension.heard();
    extension.say(&FromExtension::Call {
        id: 4,
        op: "test.caller".into(),
        args: json!({}),
    });
    let ToExtension::Done { id, body } = extension.heard() else {
        panic!("test.caller's answer");
    };
    assert_eq!(
        (id, body),
        (4, json!({"role": "ctl", "core_itself": false}))
    );
}
