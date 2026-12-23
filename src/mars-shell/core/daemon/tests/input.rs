#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::env;
use std::fs;
use std::io::Read;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use common::Core;
use common::eventually;
use common::snap;
use mars_core_proto::Role;
use mars_core_proto::client::Client;
use serde_json::json;

const SIGNATURE: &str = "SIG";
const BATCH: &str = "[[BATCH]]";
const BATCH_ANSWERS_APART: &str = "\n\n\n";
const CONNECTIONS_AT_ONCE: usize = 4;
const ANSWER_TAKES: Duration = Duration::from_millis(30);
const RELOAD_SHOWS_WITHIN: Duration = Duration::from_secs(10);

fn scratch(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("mars-core-input-{}-{name}", process::id()));
    fs::remove_dir_all(&dir).ok();
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[derive(Default)]
struct Hyprland {
    config_ran_again: AtomicBool,
    silent: AtomicBool,
    connected: AtomicUsize,
    most_connected: AtomicUsize,
}

fn event_socket(run: &Path) -> UnixListener {
    let dir = run.join("hypr").join(SIGNATURE);
    fs::create_dir_all(&dir).unwrap();
    UnixListener::bind(dir.join(".socket2.sock")).unwrap()
}

impl Hyprland {
    fn start(run: &Path) -> Arc<Hyprland> {
        let dir = run.join("hypr").join(SIGNATURE);
        fs::create_dir_all(&dir).unwrap();
        let listener = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let hyprland = Arc::new(Hyprland::default());
        let serving = Arc::clone(&hyprland);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let serving = Arc::clone(&serving);
                thread::spawn(move || serving.serve(stream));
            }
        });
        hyprland
    }

    fn serve(&self, mut stream: UnixStream) {
        let connected = self.connected.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_connected.fetch_max(connected, Ordering::SeqCst);
        let mut buffer = [0u8; 4096];
        let read = stream.read(&mut buffer).unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        thread::sleep(ANSWER_TAKES);
        self.connected.fetch_sub(1, Ordering::SeqCst);
        stream.write_all(self.answer(&request).as_bytes()).ok();
    }

    fn answer(&self, request: &str) -> String {
        if request.starts_with("eval ") {
            self.config_ran_again.store(true, Ordering::SeqCst);
            return "ok".to_string();
        }
        let Some(batch) = request.strip_prefix(BATCH) else {
            return self.answer_one(request);
        };
        if self.silent.load(Ordering::SeqCst) {
            return String::new();
        }
        let answers: Vec<String> = batch.split(';').map(|ask| self.answer_one(ask)).collect();
        answers.join(BATCH_ANSWERS_APART)
    }

    fn answer_one(&self, question: &str) -> String {
        match question {
            "j/devices" => json!({"mice": [{"name": "acme-mouse"}, {"name": "acme-touchpad"}]}),
            "j/getoption input:touchpad:natural_scroll" => {
                json!({"bool": self.config_ran_again.load(Ordering::SeqCst)})
            }
            _ => json!({}),
        }
        .to_string()
    }
}

fn core_with(run: &Path, modules: &str) -> Core {
    let config = run.join("config").display().to_string();
    Core::start_with(
        &["--modules", modules],
        &[
            ("XDG_RUNTIME_DIR", run.to_str().unwrap()),
            ("HYPRLAND_INSTANCE_SIGNATURE", SIGNATURE),
            ("XDG_CONFIG_HOME", config.as_str()),
        ],
    )
}

fn turn_natural_scrolling_on(page: &mut Client) {
    page.call("input.set", json!({"natural_scroll_touchpad": true}))
        .unwrap()
        .unwrap();
}

#[test]
fn a_change_shows_and_the_touchpad_stays() {
    let run = scratch("change");
    let _hyprland = Hyprland::start(&run);
    let core = core_with(&run, "input");
    let mut page = core.client(Role::Ctl);
    page.sub(&["input"]).unwrap().unwrap();
    let before = snap(&core.socket(), "input");
    assert_eq!(before["has_touchpad"], json!(true));
    assert_eq!(before["natural_scroll_touchpad"], json!(false));
    turn_natural_scrolling_on(&mut page);
    let after = snap(&core.socket(), "input");
    assert_eq!(after["has_touchpad"], json!(true));
    assert_eq!(after["natural_scroll_touchpad"], json!(true));
}

#[test]
fn the_last_state_stays_when_hyprland_stops_answering() {
    let run = scratch("silent");
    let hyprland = Hyprland::start(&run);
    let core = core_with(&run, "input");
    let mut page = core.client(Role::Ctl);
    page.sub(&["input"]).unwrap().unwrap();
    let before = snap(&core.socket(), "input");
    assert_eq!(before["has_touchpad"], json!(true));
    hyprland.silent.store(true, Ordering::SeqCst);
    turn_natural_scrolling_on(&mut page);
    assert_eq!(snap(&core.socket(), "input"), before);
}

#[test]
fn a_touchpad_nobody_could_ask_about_is_unknown() {
    let run = scratch("absent");
    let core = core_with(&run, "input");
    assert_eq!(snap(&core.socket(), "input")["has_touchpad"], json!(null));
}

#[test]
fn a_config_reload_stays_within_the_connection_limit() {
    let run = scratch("reload");
    let events = event_socket(&run);
    let hyprland = Hyprland::start(&run);
    let core = core_with(&run, "hypr,input,windows");
    let (mut events, _) = events.accept().unwrap();
    let mut page = core.client(Role::Ctl);
    page.sub(&["input", "windows"]).unwrap().unwrap();
    let before = snap(&core.socket(), "input");
    assert_eq!(before["natural_scroll_touchpad"], json!(false));
    hyprland.config_ran_again.store(true, Ordering::SeqCst);
    events.write_all(b"configreloaded>>\n").unwrap();
    eventually(RELOAD_SHOWS_WITHIN, || {
        snap(&core.socket(), "input")["natural_scroll_touchpad"] == json!(true)
    });
    let most = hyprland.most_connected.load(Ordering::SeqCst);
    assert!(most <= CONNECTIONS_AT_ONCE, "{most} at once");
}
