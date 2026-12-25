use std::borrow::Cow;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;

use mars_core_proto::FromCore;
use mars_core_proto::Msg;
use mars_core_proto::PROTO;
use mars_core_proto::ToCore;
use mars_core_proto::paths;
use serde_json::Value;
use serde_json::json;

use super::FORGET;
use super::PICK;
use super::StreamError;
use super::VideoEncoder;
use super::forget_at;
use super::picked_at;

const NO_ENCODER: &str = "this computer has no working video encoder";

struct FakeCore {
    folder: PathBuf,
    socket: PathBuf,
    asked: thread::JoinHandle<(String, Value)>,
}

impl FakeCore {
    fn answering(name: &str, answer: impl FnOnce(String) -> Option<Msg> + Send + 'static) -> Self {
        let folder = socket_folder(name);
        std::fs::create_dir_all(&folder).expect("a folder for the socket");
        let socket = folder.join(paths::SOCKET);
        let listener = UnixListener::bind(&socket).expect("a socket");
        let asked = thread::spawn(move || {
            let (mut client, _) = listener.accept().expect("a client");
            let mut lines = BufReader::new(client.try_clone().expect("a second handle"));
            let hello = line_from(&mut lines);
            assert!(
                matches!(&hello, ToCore::Hello { proto: PROTO, role, .. } if role == "ctl"),
                "{hello:?}"
            );
            client.write_all(&welcome().to_line()).expect("welcomed");
            let ToCore::Cmd {
                id: Some(id),
                verb,
                args,
            } = line_from(&mut lines)
            else {
                panic!("a command that wants an answer");
            };
            if let Some(reply) = answer(id) {
                client.write_all(&reply.to_line()).expect("answered");
            }
            (verb, args)
        });
        FakeCore {
            folder,
            socket,
            asked,
        }
    }

    fn asked(self) -> (String, Value) {
        let asked = self.asked.join().expect("the fake core ran");
        std::fs::remove_dir_all(&self.folder).ok();
        asked
    }
}

fn socket_folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mars-link-display-{name}-{}", std::process::id()))
}

fn line_from(lines: &mut BufReader<UnixStream>) -> ToCore {
    let mut line = String::new();
    lines.read_line(&mut line).expect("a line");
    serde_json::from_str(&line).expect("one of proto's messages")
}

fn welcome() -> Msg {
    FromCore::Welcome {
        proto: PROTO,
        build: "test".into(),
        session: "test".into(),
        profile: "test".into(),
        topics: Vec::new(),
    }
}

fn ok(data: Value) -> impl FnOnce(String) -> Option<Msg> + Send + 'static {
    move |id| {
        Some(FromCore::Ok {
            id: id.into(),
            data: Cow::Owned(data),
        })
    }
}

fn gstreamer_family() -> Value {
    json!({"family": "gstreamer"})
}

#[test]
fn a_va_answer_names_the_encoder_and_the_postprocessor_of_its_gpu() {
    let core = FakeCore::answering(
        "va",
        ok(json!({
            "kind": "va",
            "encoder": "varenderD129h264enc",
            "node": "/dev/dri/renderD129",
            "postproc": "varenderD129postproc",
        })),
    );
    assert_eq!(
        picked_at(&core.socket).expect("picked"),
        VideoEncoder::Va {
            encoder: "varenderD129h264enc".to_owned(),
            node: PathBuf::from("/dev/dri/renderD129"),
            postproc: Some("varenderD129postproc".to_owned()),
            low_power: false,
        }
    );
    assert_eq!(core.asked(), (PICK.to_owned(), gstreamer_family()));
}

#[test]
fn an_nvenc_answer_names_its_encoder() {
    let core = FakeCore::answering(
        "nvenc",
        ok(json!({"kind": "nvenc", "encoder": "nvh264enc"})),
    );
    assert_eq!(
        picked_at(&core.socket).expect("picked"),
        VideoEncoder::Nvenc {
            encoder: "nvh264enc".to_owned(),
        }
    );
    assert_eq!(core.asked(), (PICK.to_owned(), gstreamer_family()));
}

#[test]
fn a_software_answer_names_its_encoder() {
    let core = FakeCore::answering(
        "software",
        ok(json!({"kind": "software", "encoder": "openh264enc"})),
    );
    assert_eq!(
        picked_at(&core.socket).expect("picked"),
        VideoEncoder::Software {
            encoder: "openh264enc".to_owned(),
        }
    );
    assert_eq!(core.asked(), (PICK.to_owned(), gstreamer_family()));
}

#[test]
fn no_working_encoder_ends_the_stream_with_the_words_of_the_shell() {
    let core = FakeCore::answering("failed", |id| {
        Some(FromCore::Err {
            id: Some(id.into()),
            code: "failed".into(),
            msg: NO_ENCODER.into(),
            detail: None,
        })
    });
    let refused = picked_at(&core.socket).expect_err("no encoder");
    assert!(
        matches!(refused, StreamError::NoVideoEncoder(_)),
        "{refused:?}"
    );
    assert_eq!(refused.to_string(), NO_ENCODER);
    core.asked();
}

#[test]
fn a_kind_this_version_does_not_know_ends_the_stream() {
    let core = FakeCore::answering(
        "unknown-kind",
        ok(json!({"kind": "vulkan", "encoder": "vulkanh264enc"})),
    );
    let refused = picked_at(&core.socket).expect_err("an unknown kind");
    assert!(
        matches!(refused, StreamError::NoVideoEncoder(_)),
        "{refused:?}"
    );
    core.asked();
}

#[test]
fn no_socket_means_the_shell_is_not_running() {
    let nowhere = socket_folder("no-socket").join(paths::SOCKET);
    let refused = picked_at(&nowhere).expect_err("no shell");
    assert!(matches!(refused, StreamError::NoShell), "{refused:?}");
    assert_eq!(refused.to_string(), "the Mars shell isn't running");
}

#[test]
fn a_shell_that_goes_away_before_it_answers_is_not_running() {
    let core = FakeCore::answering("hung-up", |_| None);
    let refused = picked_at(&core.socket).expect_err("no answer");
    assert!(matches!(refused, StreamError::NoShell), "{refused:?}");
    core.asked();
}

#[test]
fn forgetting_tells_the_shell_which_family_failed() {
    let core = FakeCore::answering("forget", ok(json!({})));
    forget_at(&core.socket);
    assert_eq!(core.asked(), (FORGET.to_owned(), gstreamer_family()));
}
