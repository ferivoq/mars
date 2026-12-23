mod serial_port;

use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream as PeerSocket;
use std::time::Duration;

use mars_ext::util::send_if_listening;
use mars_ext::wire::FromExtension;
use serde_json::json;
use tokio::io::AsyncBufReadExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task;
use tokio::time;

use super::*;
use crate::NeverSent;
use crate::attempt::Attempt;
use crate::fake_bluez::FakeBluez;
use crate::test_accessory::NAP;
use crate::test_accessory::TestAccessory;
use crate::test_accessory::UNSUPPORTED_UUID;

const DEVICE: &str = "/org/bluez/hci0/dev_AA";
const CALL: u64 = 7;
const READ_BYTES: usize = 64;
const LONG_AFTER_EVERY_RETRY: Duration = Duration::from_hours(1);
const RUN_ENDS_WITHIN: Duration = Duration::from_mins(1);

struct CoreEnd(BufReader<UnixStream>);

impl CoreEnd {
    async fn heard(&mut self) -> FromExtension {
        let mut line = String::new();
        let read = self.0.read_line(&mut line).await;
        read.expect("a line from the extension");
        FromExtension::decode(line.as_bytes()).expect("a message")
    }

    async fn reply(&mut self) -> Result<Value, Failure> {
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

    async fn topic_became(&mut self, wanted: &Value) {
        loop {
            let heard = self.heard().await;
            if matches!(heard, FromExtension::Publish { value, .. } if value == *wanted) {
                return;
            }
        }
    }

    async fn topic(&mut self) -> Value {
        let FromExtension::Publish { topic, value } = self.heard().await else {
            panic!("a topic published expected");
        };
        assert_eq!(topic, TestAccessory::TOPIC);
        value
    }
}

struct Rig {
    watcher: Watcher<TestAccessory, FakeBluez>,
    events: Events,
    bluez_events: UnboundedSender<BluezEvent>,
    bluez: FakeBluez,
    core: CoreEnd,
}

fn rig() -> Rig {
    rig_over(FakeBluez::default())
}

fn rig_over(bluez: FakeBluez) -> Rig {
    let (ours, core_end) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (bluez_events, heard) = mpsc::unbounded_channel();
    let watcher = Watcher::over(core, bluez.clone(), heard);
    Rig {
        watcher,
        events,
        bluez_events,
        bluez,
        core: CoreEnd(BufReader::new(core_end)),
    }
}

impl Rig {
    async fn call(&mut self, op: &str, args: Value) -> Result<Value, Failure> {
        self.watcher.called(CALL, op, &args).await;
        self.core.reply().await
    }

    async fn services_read(&mut self) -> Attempt {
        let event = self.watcher.link_events.recv().await;
        let Some(LinkEvent::ServicesRead { attempt, uuids }) = event else {
            panic!("the first attempt's services expected");
        };
        let read = LinkEvent::ServicesRead {
            attempt: attempt.clone(),
            uuids,
        };
        self.watcher.link_changed(read).await;
        task::yield_now().await;
        attempt
    }

    async fn linked(&mut self) -> PeerSocket {
        self.watcher.rows_changed(&connected_accessory()).await;
        let (socket, mut peer) = PeerSocket::pair().expect("a socket pair");
        let device = DEVICE.to_string();
        let opened = BluezEvent::Opened {
            device,
            socket: OwnedFd::from(socket),
        };
        self.watcher
            .bluez_changed(opened)
            .await
            .expect("a socket taken");
        assert_eq!(written_to(&mut peer), b"hello\n");
        peer.write_all(b"level 5\n").expect("a line to the watcher");
        while view_of(self)["link"] != "ready" {
            let heard = self.watcher.link_events.recv().await;
            self.watcher
                .link_changed(heard.expect("what the socket heard"))
                .await;
        }
        peer.set_nonblocking(true)
            .expect("a socket that never blocks");
        peer
    }
}

fn written_to(peer: &mut PeerSocket) -> Vec<u8> {
    let mut read = [0; READ_BYTES];
    let count = peer.read(&mut read).expect("a frame to read");
    read[..count].to_vec()
}

fn nothing_to_read(peer: &mut PeerSocket) -> bool {
    let mut read = [0; READ_BYTES];
    let nothing = peer.read(&mut read);
    matches!(nothing, Err(error) if error.kind() == ErrorKind::WouldBlock)
}

fn connected_accessory() -> Value {
    json!([{
        "id": DEVICE,
        "connected": true,
        "product": {"id": "test-accessory", "extension": "test"},
    }])
}

fn view_of(rig: &Rig) -> Value {
    rig.watcher.devices[DEVICE].accessory.view()
}

#[test]
fn every_connected_row_core_hands_over_is_an_accessory_to_link() {
    let rows = json!([
        {
            "id": "/org/bluez/hci0/dev_AA",
            "connected": true,
            "product": {"id": "test-accessory", "extension": "test"},
        },
        {
            "id": "/org/bluez/hci0/dev_BB",
            "connected": false,
            "product": {"id": "other-accessory", "extension": "test"},
        },
        {"id": "/org/bluez/hci0/dev_CC", "connected": true},
        {"id": "/org/bluez/hci0/dev_DD", "connected": false, "wired": true},
        {"connected": true, "product": {"id": "no-id"}},
    ]);
    assert_eq!(
        connected_rows(&rows),
        BTreeMap::from([
            (
                "/org/bluez/hci0/dev_AA".to_string(),
                "test-accessory".to_string()
            ),
            ("/org/bluez/hci0/dev_CC".to_string(), String::new()),
            ("/org/bluez/hci0/dev_DD".to_string(), String::new()),
        ])
    );
    assert!(connected_rows(&Value::Null).is_empty());
}

#[test]
fn a_request_that_was_not_sent_fails_the_call_under_a_code_core_passes_on() {
    let broke = NotSent::StreamBroke(ErrorKind::BrokenPipe.into());
    let forbidden = NotSent::Forbidden(NeverSent("burn".into()));
    let codes = [
        (forbidden, "internal"),
        (NotSent::NoLink, "unavailable"),
        (broke, "failed"),
        (NotSent::TookNothing(Duration::from_secs(2)), "timeout"),
    ];
    for (not_sent, code) in codes {
        assert_eq!(Failure::from(not_sent).code, code);
    }
    let failure = Failure::from(NotSent::TookNothing(Duration::from_secs(2)));
    assert_eq!(failure.msg, "the accessory took nothing for 2 s");
    let failure = Failure::from(NotSent::NoLink);
    assert_eq!(failure.msg, "no link to the accessory");
    let failure = Failure::from(NotSent::Forbidden(NeverSent("burn".into())));
    assert_eq!(failure.msg, "burn");
}

#[tokio::test(start_paused = true)]
async fn a_disconnect_bluez_asks_for_drops_the_link_and_nothing_calls_the_accessory_back() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.services_read().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs", "ConnectProfile"]);
    let asked = BluezEvent::DisconnectAsked {
        device: DEVICE.to_string(),
    };
    assert_eq!(rig.watcher.bluez_changed(asked).await, Ok(()));
    let accessory = &rig.watcher.devices[DEVICE].accessory;
    assert_eq!(accessory.next_deadline(), None);
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.view()["link"], "failed");
    time::advance(LONG_AFTER_EVERY_RETRY).await;
    rig.watcher.deadline_passed(Instant::now()).await;
    task::yield_now().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs", "ConnectProfile"]);
    assert!(rig.watcher.link_events.try_recv().is_err());
}

#[tokio::test]
async fn a_socket_arriving_after_bluez_asked_to_disconnect_is_followed() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    let asked = BluezEvent::DisconnectAsked {
        device: DEVICE.to_string(),
    };
    assert_eq!(rig.watcher.bluez_changed(asked).await, Ok(()));
    let (socket, _peer) = PeerSocket::pair().expect("a socket pair");
    let device = DEVICE.to_string();
    let opened = BluezEvent::Opened {
        device,
        socket: OwnedFd::from(socket),
    };
    assert_eq!(rig.watcher.bluez_changed(opened).await, Ok(()));
    let accessory = &rig.watcher.devices[DEVICE].accessory;
    assert!(accessory.wants_a_link());
    assert_eq!(accessory.next_deadline(), None);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_could_not_be_opened_is_tried_again_while_the_row_stays() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    let attempt = rig.services_read().await;
    let not_opened = LinkEvent::NotOpened {
        attempt,
        why: "org.bluez.Error.InProgress".into(),
    };
    rig.watcher.link_changed(not_opened).await;
    let retry_at = rig.watcher.devices[DEVICE].accessory.next_deadline();
    let retry_at = retry_at.expect("a retry to wait for");
    rig.watcher.deadline_passed(retry_at).await;
    rig.services_read().await;
    assert_eq!(
        rig.bluez.asked(),
        ["UUIDs", "ConnectProfile", "UUIDs", "ConnectProfile"]
    );
}

#[tokio::test]
async fn a_report_of_an_attempt_the_row_has_left_behind_changes_nothing() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    let first = rig.watcher.link_events.recv().await;
    let Some(LinkEvent::ServicesRead { attempt, .. }) = first else {
        panic!("the first attempt's services expected");
    };
    let (socket, _peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    assert_eq!(rig.watcher.bluez_changed(opened).await, Ok(()));
    let stale = LinkEvent::NotOpened {
        attempt: attempt.clone(),
        why: "too late".into(),
    };
    rig.watcher.link_changed(stale).await;
    rig.watcher
        .link_changed(LinkEvent::Closed { attempt })
        .await;
    task::yield_now().await;
    assert_eq!(view_of(&rig)["link"], "connecting");
    assert!(rig.watcher.devices[DEVICE].accessory.wants_a_link());
    assert_eq!(rig.bluez.asked(), ["UUIDs", "UUIDs"]);
}

#[tokio::test]
async fn an_unsupported_accessory_is_never_asked_to_connect_its_profile() {
    let bluez = FakeBluez::with_uuids(vec![UNSUPPORTED_UUID.to_string()]);
    let mut rig = rig_over(bluez);
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.services_read().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs"]);
    assert_eq!(view_of(&rig)["link"], "unsupported");
    assert!(!rig.watcher.devices[DEVICE].accessory.wants_a_link());
}

#[tokio::test]
async fn a_supported_accessory_is_asked_to_connect_its_profile_after_its_services_are_read() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    let first = rig.watcher.link_events.recv().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs"]);
    rig.watcher.link_changed(first.expect("the services")).await;
    task::yield_now().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs", "ConnectProfile"]);
}

#[tokio::test]
async fn a_followed_socket_is_sent_what_the_accessory_wants_asked_once() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    assert!(nothing_to_read(&mut peer));
    peer.write_all(b"level 6\n").expect("a line to the watcher");
    let heard = rig.watcher.link_events.recv().await;
    rig.watcher
        .link_changed(heard.expect("what the socket heard"))
        .await;
    assert_eq!(view_of(&rig)["level"], 6);
    assert!(nothing_to_read(&mut peer));
}

#[tokio::test]
async fn a_topic_reaches_the_accessories_there_and_those_that_come_after_it() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let told = |value: &str| Event::Topic {
        topic: "mood".into(),
        value: json!(value),
    };
    rig.watcher.took(told("calm")).await;
    assert_eq!(view_of(&rig)["mood"], "calm");
    assert_eq!(written_to(&mut peer), b"hello\n");
    rig.watcher.rows_changed(&json!([])).await;
    rig.watcher.rows_changed(&connected_accessory()).await;
    assert_eq!(view_of(&rig)["mood"], "calm");
}

#[tokio::test]
async fn a_set_the_accessory_takes_is_written_answered_and_published() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let args = json!({"device": DEVICE, "control": "volume", "value": 4});
    assert_eq!(rig.call("set", args).await, Ok(json!({"ok": true})));
    assert_eq!(written_to(&mut peer), b"volume 4\nvolume?\n");
    assert_eq!(rig.core.topic().await[DEVICE]["volume"], 4);
    let args = json!({"device": DEVICE, "on": true});
    assert_eq!(rig.call("ring", args).await, Ok(json!({"ok": true})));
    assert_eq!(written_to(&mut peer), b"ring on\n");
    assert_eq!(rig.core.topic().await[DEVICE]["ringing"], true);
}

#[tokio::test(start_paused = true)]
async fn an_accessory_that_asks_to_be_woken_is_woken_once_its_time_comes_and_asked_again() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    peer.write_all(b"nap\n").expect("a line to the watcher");
    let heard = rig.watcher.link_events.recv().await;
    rig.watcher
        .link_changed(heard.expect("what the socket heard"))
        .await;
    let wake_at = rig.watcher.devices[DEVICE].accessory.wake_at();
    let wake_at = wake_at.expect("a time to be woken");
    rig.watcher.deadline_passed(wake_at - NAP / 2).await;
    assert!(nothing_to_read(&mut peer));
    rig.watcher.deadline_passed(wake_at).await;
    assert_eq!(written_to(&mut peer), b"hello\n");
    assert_eq!(rig.watcher.devices[DEVICE].accessory.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn an_accessory_that_gives_up_when_woken_has_its_socket_closed_and_waits_for_a_retry() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    peer.write_all(b"sulk\nnap\n")
        .expect("lines to the watcher");
    for _ in 0..2 {
        let heard = rig.watcher.link_events.recv().await;
        rig.watcher
            .link_changed(heard.expect("what the socket heard"))
            .await;
    }
    let wake_at = rig.watcher.devices[DEVICE].accessory.wake_at();
    rig.watcher
        .deadline_passed(wake_at.expect("a time to be woken"))
        .await;
    assert!(!rig.watcher.devices[DEVICE].is_followed());
    assert_eq!(view_of(&rig)["link"], "connecting");
    assert!(
        rig.watcher.devices[DEVICE]
            .accessory
            .next_deadline()
            .is_some()
    );
    task::yield_now().await;
    peer.set_nonblocking(false).expect("a socket that blocks");
    peer.set_read_timeout(Some(Duration::from_secs(1)))
        .expect("a read that gives up");
    assert_eq!(peer.read(&mut [0; READ_BYTES]).ok(), Some(0));
}

#[tokio::test]
async fn a_followed_socket_of_a_device_its_services_show_unsupported_is_closed() {
    let bluez = FakeBluez::with_uuids(vec![UNSUPPORTED_UUID.to_string()]);
    let mut rig = rig_over(bluez);
    rig.watcher.rows_changed(&connected_accessory()).await;
    let (socket, _peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    rig.watcher
        .bluez_changed(opened)
        .await
        .expect("a socket taken");
    while view_of(&rig)["uuids_read"] == 0 {
        let event = time::timeout(RUN_ENDS_WITHIN, rig.watcher.link_events.recv()).await;
        let event = event.expect("the services read in time");
        rig.watcher.link_changed(event.expect("an event")).await;
    }
    assert_eq!(view_of(&rig)["link"], "unsupported");
    assert!(!rig.watcher.devices[DEVICE].is_followed());
}

#[tokio::test]
async fn a_second_socket_for_a_followed_device_starts_its_link_afresh() {
    let mut rig = rig();
    let _first = rig.linked().await;
    let (socket, mut peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    rig.watcher
        .bluez_changed(opened)
        .await
        .expect("a socket taken");
    assert_eq!(written_to(&mut peer), b"hello\n");
    assert_eq!(view_of(&rig)["link"], "connecting");
    assert_eq!(view_of(&rig)["level"], Value::Null);
}

#[tokio::test]
async fn a_socket_arriving_before_the_services_are_read_reads_them_and_connects_no_profile() {
    let bluez = FakeBluez::with_uuids(vec![TestAccessory::LINKED_BY.uuids()[0].to_string()]);
    let mut rig = rig_over(bluez);
    rig.watcher.rows_changed(&connected_accessory()).await;
    let (socket, mut peer) = PeerSocket::pair().expect("a socket pair");
    let opened = BluezEvent::Opened {
        device: DEVICE.to_string(),
        socket: OwnedFd::from(socket),
    };
    rig.watcher
        .bluez_changed(opened)
        .await
        .expect("a socket taken");
    assert_eq!(written_to(&mut peer), b"hello\n");
    while view_of(&rig)["uuids_read"] == 0 {
        let event = time::timeout(RUN_ENDS_WITHIN, rig.watcher.link_events.recv()).await;
        let event = event.expect("the services read in time");
        rig.watcher.link_changed(event.expect("an event")).await;
    }
    task::yield_now().await;
    assert!(!rig.bluez.asked().contains(&"ConnectProfile"));
    assert!(rig.watcher.devices[DEVICE].is_followed());
}

#[tokio::test]
async fn a_set_the_accessory_holds_is_answered_and_what_it_then_owes_is_written() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let args = json!({"device": DEVICE, "control": "later", "value": 1});
    assert_eq!(rig.call("set", args).await, Ok(json!({"ok": true})));
    assert_eq!(written_to(&mut peer), b"volume?\n");
}

#[tokio::test]
async fn a_set_the_accessory_refuses_is_a_failure_with_the_refusals_code_and_writes_nothing() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let args = json!({"device": DEVICE, "control": "volume", "value": 11});
    let failure = rig.call("set", args).await.expect_err("a value too high");
    assert_eq!(failure.code, "bad_request");
    assert_eq!(failure.msg, "volume takes a level from 0 to 10");
    assert!(nothing_to_read(&mut peer));
    let mut waiting = rig_over(FakeBluez::default());
    waiting.watcher.rows_changed(&connected_accessory()).await;
    let args = json!({"device": DEVICE, "on": true});
    let failure = waiting.call("ring", args).await.expect_err("no link yet");
    assert_eq!(failure.code, "unavailable");
}

#[tokio::test]
async fn an_unknown_control_is_a_bad_request_before_the_device_is_looked_up() {
    let mut rig = rig();
    let args = json!({"device": "/nowhere", "control": "nope", "value": 1});
    let failure = rig.call("set", args).await.expect_err("no such control");
    assert_eq!(failure, Failure::new("bad_request", "no control nope"));
    let args = json!({"device": "/nowhere", "control": "volume", "value": 1});
    let failure = rig.call("set", args).await.expect_err("no such device");
    assert_eq!(failure.code, "not_found");
    let args = json!({"control": "volume"});
    let failure = rig.call("set", args).await.expect_err("no device named");
    assert_eq!(failure, Failure::new("bad_request", "device: text"));
}

#[tokio::test]
async fn a_frame_on_the_never_send_list_is_not_written_and_fails_as_internal() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let args = json!({"device": DEVICE, "control": "burn", "value": null});
    let failure = rig.call("set", args).await.expect_err("a frame never sent");
    assert_eq!(failure.code, "internal");
    assert!(nothing_to_read(&mut peer));
    assert_eq!(view_of(&rig)["link"], "ready");
}

#[tokio::test]
async fn a_request_the_accessory_cannot_frame_fails_as_internal_and_writes_nothing() {
    let mut rig = rig();
    let mut peer = rig.linked().await;
    let args = json!({"device": DEVICE, "control": "jam", "value": null});
    let failure = rig.call("set", args).await.expect_err("no frame to send");
    assert_eq!(
        failure,
        Failure::new("internal", "no frame can carry a jam")
    );
    assert!(nothing_to_read(&mut peer));
}

#[tokio::test]
async fn ring_needs_a_true_or_false_and_a_known_device() {
    let mut rig = rig();
    let args = json!({"device": DEVICE, "on": "yes"});
    let failure = rig.call("ring", args).await.expect_err("not a bool");
    assert_eq!(failure, Failure::new("bad_request", "on: true or false"));
    let args = json!({"device": DEVICE, "on": true});
    let failure = rig.call("ring", args).await.expect_err("no such device");
    assert_eq!(failure.code, "not_found");
}

#[tokio::test]
async fn retry_begins_a_fresh_attempt_after_a_failure_and_is_refused_when_unsupported() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.services_read().await;
    let asked = BluezEvent::DisconnectAsked {
        device: DEVICE.to_string(),
    };
    assert_eq!(rig.watcher.bluez_changed(asked).await, Ok(()));
    assert_eq!(view_of(&rig)["link"], "failed");
    let args = json!({"device": DEVICE});
    assert_eq!(rig.call("retry", args).await, Ok(json!({"ok": true})));
    assert_eq!(view_of(&rig)["link"], "connecting");
    rig.services_read().await;
    assert_eq!(rig.bluez.asked().len(), 4);
    let bluez = FakeBluez::with_uuids(vec![UNSUPPORTED_UUID.to_string()]);
    let mut unsupported = rig_over(bluez);
    unsupported
        .watcher
        .rows_changed(&connected_accessory())
        .await;
    unsupported.services_read().await;
    let args = json!({"device": DEVICE});
    let failure = unsupported
        .call("retry", args)
        .await
        .expect_err("unsupported");
    assert_eq!(failure.code, "bad_request");
}

#[tokio::test]
async fn a_verb_core_does_not_know_is_unknown() {
    let mut rig = rig();
    let failure = rig
        .call("explode", json!({}))
        .await
        .expect_err("no such verb");
    assert_eq!(failure, Failure::new("unknown", "no command explode"));
}

#[tokio::test]
async fn a_row_that_leaves_drops_its_link_and_the_topic_forgets_it() {
    let mut rig = rig();
    let _peer = rig.linked().await;
    rig.watcher.rows_changed(&json!([])).await;
    rig.core.topic_became(&json!({})).await;
    assert!(rig.watcher.devices.is_empty());
}

#[tokio::test(start_paused = true)]
async fn bluez_leaving_ends_the_run_with_an_error_and_nothing_more_is_asked_of_it() {
    for why in [BluezLeft::ReleasedTheProfile, BluezLeft::ChangedHands] {
        let rig = rig();
        send_if_listening(&rig.bluez_events, BluezEvent::Left(why));
        let ended = time::timeout(RUN_ENDS_WITHIN, rig.watcher.run(rig.events)).await;
        let error = ended
            .expect("a run that ends")
            .expect_err("a run that failed");
        assert_eq!(error.downcast_ref::<BluezLeft>(), Some(&why));
        assert!(rig.bluez.asked().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn core_hanging_up_ends_the_run_cleanly_once_the_profile_is_unregistered() {
    let rig = rig();
    drop(rig.core);
    let ended = time::timeout(RUN_ENDS_WITHIN, rig.watcher.run(rig.events)).await;
    assert!(ended.expect("a run that ends").is_ok());
    assert_eq!(rig.bluez.asked(), ["UnregisterProfiles"]);
}

#[tokio::test(start_paused = true)]
async fn core_hanging_up_disconnects_each_profile_link_still_wanted_before_unregistering() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.services_read().await;
    drop(rig.core);
    let ended = time::timeout(RUN_ENDS_WITHIN, rig.watcher.run(rig.events)).await;
    assert!(ended.expect("a run that ends").is_ok());
    assert_eq!(
        rig.bluez.asked(),
        [
            "UUIDs",
            "ConnectProfile",
            "DisconnectProfile",
            "UnregisterProfiles"
        ]
    );
}
