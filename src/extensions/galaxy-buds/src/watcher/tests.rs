use std::io::ErrorKind;
use std::os::unix::net::UnixStream as EarbudsSocket;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::Duration;

use mars_ext::util::send_if_listening;
use tokio::net::UnixStream;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task;
use tokio::time;

use super::*;
use crate::bluez::BluezError;
use crate::forbidden::NeverSent;

const EARBUDS: &str = "/org/bluez/hci0/dev_AA";
const BUDS4_PRO: u16 = 0x0167;
const LONG_AFTER_EVERY_RETRY: Duration = Duration::from_hours(1);
const RUN_ENDS_WITHIN: Duration = Duration::from_mins(1);

#[derive(Clone, Default)]
struct FakeBluez {
    asked: Arc<Mutex<Vec<&'static str>>>,
}

impl FakeBluez {
    fn note(&self, call: &'static str) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(call);
    }

    fn asked(&self) -> Vec<&'static str> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }
}

impl Bluetooth for FakeBluez {
    async fn model_id(&self, _device: &str) -> Result<Option<u16>, BluezError> {
        self.note("UUIDs");
        Ok(Some(BUDS4_PRO))
    }

    async fn connect_profile(&self, _device: &str) -> Result<(), BluezError> {
        self.note("ConnectProfile");
        Ok(())
    }

    async fn disconnect_profile(&self, _device: &str) -> Result<(), BluezError> {
        self.note("DisconnectProfile");
        Ok(())
    }

    async fn unregister_profile(&self) -> Result<(), BluezError> {
        self.note("UnregisterProfile");
        Ok(())
    }
}

struct Rig {
    watcher: Watcher<FakeBluez>,
    events: Events,
    link_events: UnboundedSender<LinkEvent>,
    bluez: FakeBluez,
    core_end: UnixStream,
}

fn rig() -> Rig {
    let (ours, core_end) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (link_events, heard) = mpsc::unbounded_channel();
    let bluez = FakeBluez::default();
    let watcher = Watcher {
        core,
        links: Links::new(bluez.clone(), link_events.clone()),
        devices: BTreeMap::new(),
        link_events: heard,
        published: None,
    };
    Rig {
        watcher,
        events,
        link_events,
        bluez,
        core_end,
    }
}

fn connected_earbuds() -> Value {
    json!([{
        "id": EARBUDS,
        "connected": true,
        "product": {"id": "samsung-galaxy-buds4-pro", "extension": "galaxy-buds"},
    }])
}

#[test]
fn every_connected_row_core_hands_over_is_its_buds() {
    let rows = json!([
        {
            "id": "/org/bluez/hci0/dev_AA",
            "connected": true,
            "product": {"id": "samsung-galaxy-buds4-pro", "extension": "galaxy-buds"},
        },
        {
            "id": "/org/bluez/hci0/dev_BB",
            "connected": false,
            "product": {"id": "samsung-galaxy-buds3-pro", "extension": "galaxy-buds"},
        },
        {"id": "/org/bluez/hci0/dev_CC", "connected": true},
        {"connected": true, "product": {"id": "samsung-galaxy-buds2"}},
    ]);
    let buds = connected_buds(&rows);
    assert_eq!(
        buds,
        BTreeMap::from([
            (
                "/org/bluez/hci0/dev_AA".to_string(),
                "samsung-galaxy-buds4-pro".to_string()
            ),
            ("/org/bluez/hci0/dev_CC".to_string(), String::new()),
        ])
    );
    assert!(connected_buds(&Value::Null).is_empty());
}

#[test]
fn a_refusal_goes_to_core_under_a_code_core_passes_on() {
    let codes = [
        (Refused::NotReady, "unavailable"),
        (Refused::UnsupportedModel, "bad_request"),
        (Refused::NotOnThisModel("ambient_level"), "bad_request"),
        (Refused::NotReported("anc_level"), "unavailable"),
        (
            Refused::BadValue {
                control: "noise",
                takes: "one of off, anc".into(),
            },
            "bad_request",
        ),
    ];
    for (refused, code) in codes {
        assert_eq!(Failure::from(refused).code, code);
    }
    let failure = Failure::from(Refused::NotOnThisModel("ambient_level"));
    assert_eq!(failure.msg, "this model has no ambient_level");
    let failure = Failure::from(Refused::NotReported("anc_level"));
    assert_eq!(failure.msg, "the earbuds haven't reported their anc_level");
}

#[test]
fn a_request_that_was_not_sent_fails_the_call_under_a_code_core_passes_on() {
    let broke = NotSent::StreamBroke(ErrorKind::BrokenPipe.into());
    let codes = [
        (NotSent::Forbidden(NeverSent(0xd4)), "internal"),
        (NotSent::NoLink, "unavailable"),
        (broke, "failed"),
        (NotSent::TookNothing, "timeout"),
    ];
    for (not_sent, code) in codes {
        assert_eq!(Failure::from(not_sent).code, code);
    }
    let failure = Failure::from(NotSent::TookNothing);
    assert_eq!(failure.msg, "the earbuds took nothing for 2 s");
    let failure = Failure::from(NotSent::Forbidden(NeverSent(0xd4)));
    assert_eq!(failure.msg, "0xd4 is never sent to the earbuds");
}

#[tokio::test(start_paused = true)]
async fn a_disconnect_bluez_asks_for_drops_the_link_and_nothing_calls_the_earbuds_back() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_earbuds());
    let identified = rig.watcher.link_events.recv().await;
    let identified = identified.expect("the first attempt's report");
    assert_eq!(rig.watcher.link_changed(identified).await, Ok(()));
    assert_eq!(rig.bluez.asked(), ["UUIDs", "ConnectProfile"]);
    let asked = LinkEvent::DisconnectAsked {
        device: EARBUDS.to_string(),
    };
    assert_eq!(rig.watcher.link_changed(asked).await, Ok(()));
    let buds = &rig.watcher.devices[EARBUDS].buds;
    assert_eq!(buds.next_deadline(), None);
    assert!(!buds.wants_a_link());
    assert_eq!(buds.view()["link"], "failed");
    time::advance(LONG_AFTER_EVERY_RETRY).await;
    rig.watcher.deadline_passed(Instant::now());
    task::yield_now().await;
    assert_eq!(rig.bluez.asked(), ["UUIDs", "ConnectProfile"]);
    assert!(rig.watcher.link_events.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn a_socket_arriving_after_bluez_asked_to_disconnect_is_followed() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_earbuds());
    let device = EARBUDS.to_string();
    let asked = LinkEvent::DisconnectAsked {
        device: device.clone(),
    };
    assert_eq!(rig.watcher.link_changed(asked).await, Ok(()));
    let (socket, _earbuds) = EarbudsSocket::pair().expect("a socket pair");
    let socket = OwnedFd::from(socket);
    let opened = LinkEvent::Opened { device, socket };
    assert_eq!(rig.watcher.link_changed(opened).await, Ok(()));
    let buds = &rig.watcher.devices[EARBUDS].buds;
    assert!(buds.wants_a_link());
    assert_eq!(buds.next_deadline(), None);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_could_not_be_opened_is_tried_again_while_the_row_stays() {
    let mut rig = rig();
    rig.watcher.rows_changed(&connected_earbuds());
    let identified = rig.watcher.link_events.recv().await;
    let Some(LinkEvent::Identified { attempt, .. }) = identified else {
        panic!("the first attempt's report expected");
    };
    let not_opened = LinkEvent::NotOpened {
        attempt,
        why: "org.bluez.Error.InProgress".into(),
    };
    assert_eq!(rig.watcher.link_changed(not_opened).await, Ok(()));
    let retry_at = rig.watcher.devices[EARBUDS].buds.next_deadline();
    let retry_at = retry_at.expect("a retry to wait for");
    rig.watcher.deadline_passed(retry_at);
    let tried_again = rig.watcher.link_events.recv().await;
    assert!(matches!(tried_again, Some(LinkEvent::Identified { .. })));
    assert_eq!(
        rig.bluez.asked(),
        ["UUIDs", "ConnectProfile", "UUIDs", "ConnectProfile"]
    );
}

#[tokio::test(start_paused = true)]
async fn bluez_leaving_ends_the_run_with_an_error_and_nothing_more_is_asked_of_it() {
    for why in [BluezLeft::ReleasedTheProfile, BluezLeft::ChangedHands] {
        let rig = rig();
        send_if_listening(&rig.link_events, LinkEvent::BluezLeft(why));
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
    drop(rig.core_end);
    let ended = time::timeout(RUN_ENDS_WITHIN, rig.watcher.run(rig.events)).await;
    assert!(ended.expect("a run that ends").is_ok());
    assert_eq!(rig.bluez.asked(), ["UnregisterProfile"]);
}
