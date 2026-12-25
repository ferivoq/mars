use std::os::fd::OwnedFd;
use std::time::Duration;

use mars_ext::wire::FromExtension;
use mars_ext::wire::ToExtension;
use mars_ext_accessory::BluezEvent;
use mars_ext_accessory::FakeBluez;
use mars_ext_accessory::Watcher;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::time;

use super::*;
use crate::captures::BATTERY_READ_REQUEST;

const DEVICE: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_01";
const ENDS_WITHIN: Duration = Duration::from_secs(5);
const PRODUCTS: [&str; 6] = [
    FREEBUDS_5I,
    SE_4_ANC,
    STUDIO,
    "huawei-freebuds-7i",
    "huawei-freebuds-4i",
    "huawei-freeclip-2",
];

fn values_of(control: Control) -> Vec<Value> {
    let keys: &[&str] = match control {
        Control::Noise => &["off", "anc", "awareness"],
        Control::AncLevel => &["general", "cozy", "ultra", "dynamic"],
        Control::AwarenessLevel => &["normal", "voice_boost"],
        Control::Equalizer => &["default", "bass_boost", "treble_boost", "voices"],
        Control::Gesture(gesture, _) => {
            let actions = gesture.actions().iter();
            return actions.map(|action| json!(action.key)).collect();
        }
        Control::Switch(_) => return vec![json!(false), json!(true)],
    };
    keys.iter().map(|key| json!(key)).collect()
}

#[test]
fn control_knows_every_control_word_and_no_other() {
    for (control, word) in CONTROLS {
        assert_eq!(Earbuds::control(word), Some(control), "{word}");
        assert_eq!(control.word(), word);
    }
    for word in ["", "double_tap", "swipe_left", "ring", "retry", "battery"] {
        assert_eq!(Earbuds::control(word), None, "{word}");
    }
}

#[test]
fn ringing_is_refused() {
    let buds = ready(FREEBUDS_5I);
    for on in [true, false] {
        assert_eq!(buds.ring_request(on), Err(Refused::NotOnThisModel("ring")));
    }
}

#[test]
fn every_request_ready_earbuds_can_make_is_framed_and_passes_the_never_sent_check() {
    for product in PRODUCTS {
        let buds = answered_all(product);
        let reads = Features::of_product(product).reads().into_iter();
        let reads = reads.map(Request::Read);
        let values = CONTROLS.into_iter().flat_map(|(control, _)| {
            let values = values_of(control).into_iter();
            values.map(move |value| (control, value))
        });
        let sets = values.filter_map(|(control, value)| buds.set_request(control, &value).ok());
        for request in reads.chain(sets) {
            let bytes = Earbuds::framed(request).expect("a request that may be sent");
            assert!(!Earbuds::never_sent(&bytes), "{product} {request:?}");
        }
    }
}

async fn published(core: &mut BufReader<UnixStream>) -> Value {
    loop {
        let mut line = String::new();
        let read = core.read_line(&mut line).await;
        assert!(read.expect("a line from the extension") > 0);
        let heard = FromExtension::decode(line.as_bytes()).expect("a message");
        if let FromExtension::Publish { topic, value } = heard {
            assert_eq!(topic, TOPIC);
            return value;
        }
    }
}

async fn connect_and_report(core_end: UnixStream, mut peer: UnixStream) {
    let mut core = BufReader::new(core_end);
    let rows = json!([{
        "id": DEVICE,
        "connected": true,
        "product": {"id": SE_4_ANC, "extension": "huawei-audio"},
    }]);
    let topic = ToExtension::Topic {
        topic: "bluetooth.devices".to_string(),
        value: rows,
    };
    let sent = core.get_mut().write_all(&topic.encode()).await;
    sent.expect("the rows sent");
    let mut asked = vec![0; BATTERY_READ_REQUEST.len()];
    peer.read_exact(&mut asked).await.expect("the battery read");
    assert_eq!(asked, BATTERY_READ_REQUEST);
    peer.write_all(BATTERY_SE_4).await.expect("the reply sent");
    let mut entry = published(&mut core).await[DEVICE].clone();
    while entry["link"] != "ready" {
        entry = published(&mut core).await[DEVICE].clone();
    }
    let battery = json!({"left": 100, "right": 100, "case": 84, "single": null});
    assert_eq!(entry["battery"], battery);
}

#[tokio::test]
async fn a_connected_row_from_core_gets_its_battery_asked_for_and_shown() {
    let (ours, core_end) = UnixStream::pair().expect("a socket pair");
    let (core, events) = mars_ext::connect(ours);
    let (_bluez_events, heard) = mpsc::unbounded_channel::<BluezEvent>();
    let bluez = FakeBluez::with_uuids(vec![SERIAL_PORT_SERVICE.to_string()]);
    let (socket, peer) = UnixStream::pair().expect("a socket pair");
    let socket = socket.into_std().expect("a socket of the standard library");
    bluez.serial_port_will_open(OwnedFd::from(socket));
    let watcher: Watcher<Earbuds, FakeBluez> = Watcher::over(core, bluez.clone(), heard);
    let through = time::timeout(ENDS_WITHIN, connect_and_report(core_end, peer));
    tokio::select! {
        ended = watcher.run(events) => panic!("the watcher ended: {ended:?}"),
        done = through => done.expect("the battery within the time"),
    }
    assert_eq!(bluez.asked(), ["UUIDs", "OpenSerialPort"]);
}
