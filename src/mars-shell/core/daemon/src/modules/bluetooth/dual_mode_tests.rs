use serde_json::{Value, json};

use super::view::{self, Order};
use crate::modules::bluetooth::products::tests::{device, objects};
use crate::util::charge::Levels;
use crate::util::objmgr::Objects;

const SPEAKER: &str = "/org/bluez/hci0/dev_amp";
const ADDRESS: &str = "AA:00:00:00:00:40";
const CLASSIC_BEARER: &str = "org.bluez.Bearer.BREDR1";
const AUDIO_SOURCE: &str = "0000110a-0000-1000-8000-00805f9b34fb";
const AUDIO_SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const HANDSFREE: &str = "0000111e-0000-1000-8000-00805f9b34fb";
const AUDIO_STREAM_CONTROL: &str = "0000184e-0000-1000-8000-00805f9b34fb";
const BROADCAST_AUDIO_SCAN: &str = "0000184f-0000-1000-8000-00805f9b34fb";
const PUBLISHED_AUDIO_CAPABILITIES: &str = "00001850-0000-1000-8000-00805f9b34fb";
const KEYBOARD_OVER_LE: &str = "00001812-0000-1000-8000-00805f9b34fb";

fn only_device(fields: &Value) -> Objects {
    objects(&[("dev_amp", device(ADDRESS, fields))])
}

fn with_classic_bearer(mut objs: Objects, bearer: &Value) -> Objects {
    objs.entry(SPEAKER.into()).or_default().insert(
        CLASSIC_BEARER.into(),
        bearer.as_object().cloned().unwrap_or_default(),
    );
    objs
}

fn le_link_alone_up(services: &[&str]) -> Objects {
    let device = json!({"Name": "Amp 40", "Paired": true, "Connected": true, "UUIDs": services});
    let bearer = json!({"Paired": true, "Bonded": true, "Connected": false});
    with_classic_bearer(only_device(&device), &bearer)
}

fn row(objs: &Objects) -> Value {
    let (_, rows) = view::main(
        &view::read(Some(objs)),
        &mut Order::default(),
        Levels::default().warn_at,
    );
    rows.into_iter()
        .find(|listed| listed["id"] == SPEAKER)
        .expect("the speaker has a row")
}

fn connected_where(objs: &Objects) -> Value {
    json!({
        "row": row(objs)["connected"],
        "bar": view::bar(Some(objs))["kind"],
        "paired": view::paired(Some(objs))["devices"][0]["connected"],
        "sound": view::connected_devices(objs).contains(SPEAKER),
    })
}

fn everywhere(connected: bool) -> Value {
    let bar = if connected { "connected" } else { "on" };
    json!({"row": connected, "bar": bar, "paired": connected, "sound": connected})
}

fn names(objs: &Objects) -> Value {
    json!({
        "row": row(objs)["name"],
        "paired": view::paired(Some(objs))["devices"][0]["name"],
    })
}

fn named_everywhere(name: &str) -> Value {
    json!({"row": name, "paired": name})
}

#[test]
fn a_classic_speaker_whose_le_link_alone_is_up_is_not_connected() {
    let objs = le_link_alone_up(&[AUDIO_SINK]);
    assert_eq!(connected_where(&objs), everywhere(false));
    assert_eq!(row(&objs)["sub"], Value::Null);
    assert_eq!(view::bar(Some(&objs))["devices"], json!([]));
}

#[test]
fn a_classic_speaker_is_connected_while_its_classic_link_is_up() {
    let mut objs = le_link_alone_up(&[AUDIO_SINK]);
    let bearer = objs
        .get_mut(SPEAKER)
        .and_then(|interfaces| interfaces.get_mut(CLASSIC_BEARER))
        .expect("the speaker has a classic bearer");
    bearer.insert("Connected".into(), true.into());
    assert_eq!(connected_where(&objs), everywhere(true));
    assert_eq!(row(&objs)["sub"], "Connected");
    assert_eq!(view::bar(Some(&objs))["devices"], json!(["Amp 40"]));
}

#[test]
fn every_classic_audio_service_counts_in_either_letter_case() {
    let shouted = AUDIO_SINK.to_uppercase();
    for service in [AUDIO_SINK, HANDSFREE, shouted.as_str()] {
        let objs = le_link_alone_up(&[KEYBOARD_OVER_LE, service]);
        assert_eq!(connected_where(&objs), everywhere(false), "{service}");
    }
}

#[test]
fn a_device_that_only_sends_sound_is_connected_by_any_link() {
    let objs = le_link_alone_up(&[KEYBOARD_OVER_LE, AUDIO_SOURCE]);
    assert_eq!(connected_where(&objs), everywhere(true));
}

#[test]
fn a_device_with_le_audio_is_connected_by_any_link() {
    for le_audio in [
        AUDIO_STREAM_CONTROL,
        BROADCAST_AUDIO_SCAN,
        PUBLISHED_AUDIO_CAPABILITIES,
    ] {
        let objs = le_link_alone_up(&[AUDIO_SINK, le_audio]);
        assert_eq!(connected_where(&objs), everywhere(true), "{le_audio}");
    }
}

#[test]
fn a_device_without_classic_audio_is_connected_by_any_link() {
    let objs = le_link_alone_up(&[KEYBOARD_OVER_LE]);
    assert_eq!(connected_where(&objs), everywhere(true));
}

#[test]
fn a_classic_bearer_that_is_not_paired_decides_nothing() {
    let device =
        json!({"Name": "Amp 40", "Paired": true, "Connected": true, "UUIDs": [AUDIO_SINK]});
    let unpaired_bearer = json!({"Paired": false, "Bonded": false, "Connected": false});
    let objs = with_classic_bearer(only_device(&device), &unpaired_bearer);
    assert_eq!(connected_where(&objs), everywhere(true));
}

#[test]
fn a_device_without_bearers_is_connected_as_the_device_says() {
    for connected in [false, true] {
        let device = json!({"Name": "Amp 40", "Paired": true, "Connected": connected, "UUIDs": [AUDIO_SINK]});
        let objs = only_device(&device);
        assert_eq!(connected_where(&objs), everywhere(connected));
    }
}

#[test]
fn the_le_ending_of_the_name_a_device_sent_is_dropped() {
    let sent =
        json!({"Name": "Amp 40 [LE]", "Alias": "Amp 40 [LE]", "Paired": true, "Connected": true});
    let objs = only_device(&sent);
    assert_eq!(names(&objs), named_everywhere("Amp 40"));
    assert_eq!(view::bar(Some(&objs))["devices"], json!(["Amp 40"]));
}

#[test]
fn the_le_ending_is_dropped_from_a_name_that_has_no_alias() {
    let mut without_alias = device(ADDRESS, &json!({"Name": "Amp 40 [LE]", "Paired": true}));
    without_alias.remove("Alias");
    let objs = objects(&[("dev_amp", without_alias)]);
    assert_eq!(names(&objs), named_everywhere("Amp 40"));
}

#[test]
fn a_name_the_person_gave_keeps_its_le_ending() {
    let renamed =
        json!({"Name": "Amp 40 [LE]", "Alias": "Garage [LE]", "Paired": true, "Connected": true});
    let objs = only_device(&renamed);
    assert_eq!(names(&objs), named_everywhere("Garage [LE]"));
    assert_eq!(view::bar(Some(&objs))["devices"], json!(["Garage [LE]"]));
}

#[test]
fn only_an_ending_is_dropped_and_never_the_whole_name() {
    for kept in ["Amp [LE] 40", "Amp 40[LE]", " [LE]"] {
        let objs = only_device(&json!({"Name": kept, "Paired": true}));
        assert_eq!(names(&objs), named_everywhere(kept));
    }
}
