use serde_json::json;
use tokio::time::Instant;

use super::*;
use crate::captures;
use crate::captures::bytes;
use crate::frame;
use crate::frame::FIRST_FSN;
use crate::message::BassStep;
use crate::message::Preset;

mod presets;
mod read_back;
mod ring;
mod sets;
mod timer;

const EVERY_PRODUCT: [&str; 12] = [
    "nothing-ear-1",
    "nothing-ear-2",
    "nothing-ear",
    "nothing-ear-a",
    "nothing-feraligatr",
    "nothing-headphone-1",
    "nothing-cmf-buds-pro-2",
    "nothing-cmf-buds-2",
    "nothing-cmf-buds-2-plus",
    "nothing-cmf-buds-2a",
    "nothing-cmf-buds",
    "",
];
const EVERY_ANSWER: [&str; 6] = [
    captures::NOISE_TRANSPARENCY_LAST_ADAPTIVE,
    captures::LATENCY_OFF,
    captures::BUILT_IN_EAR_ON,
    captures::BUILT_PRESET_CLASSICAL,
    captures::BUILT_BASS_ON_THIRD_STEP,
    captures::BUILT_FIRMWARE,
];

fn hear(earphones: &mut Earphones, capture: &str) {
    let frame = frame::the_one_frame_in(&bytes(capture)).expect("a whole frame");
    earphones.received(&frame);
}

fn ready(product: &str) -> Earphones {
    let mut earphones = Earphones::of_product(product);
    hear(&mut earphones, captures::BUILT_DEVICE_INFO);
    hear(&mut earphones, captures::EAR3_BATTERY_ALL);
    for answer in EVERY_ANSWER {
        hear(&mut earphones, answer);
    }
    send_owed(&mut earphones);
    earphones
}

fn hear_built(earphones: &mut Earphones, command: u16, fsn: u8, payload: &[u8]) {
    let built = frame::encoded(command, fsn, payload);
    let frame = frame::the_one_frame_in(&built).expect("a whole frame");
    earphones.received(&frame);
}

fn owed(earphones: &Earphones) -> Vec<Request> {
    let numbered = earphones.to_ask().into_iter();
    numbered.map(|numbered| numbered.request).collect()
}

fn send_owed(earphones: &mut Earphones) -> Vec<Numbered> {
    let owed = earphones.to_ask();
    for numbered in &owed {
        earphones.sent(*numbered);
    }
    owed
}

fn set(earphones: &Earphones, word: &str, value: &Value) -> Result<Request, Refused> {
    let control = Earphones::control(word).expect("a control");
    let numbered = earphones.set_request(control, value);
    numbered.map(|numbered| numbered.request)
}

fn take(earphones: &mut Earphones, word: &str, value: &Value) -> Result<Taken<Numbered>, Refused> {
    let control = Earphones::control(word).expect("a control");
    earphones.take_set(control, value)
}

fn write(earphones: &mut Earphones, word: &str, value: &Value) -> Numbered {
    let Ok(Taken::Write(numbered)) = take(earphones, word, value) else {
        panic!("{word} is written at once");
    };
    earphones.sent(numbered);
    numbered
}

fn sent_bytes(earphones: &mut Earphones, word: &str, value: &Value) -> Vec<u8> {
    let control = Earphones::control(word).expect("a control");
    let numbered = earphones.set_request(control, value).expect("a request");
    earphones.sent(numbered);
    numbered.request.frame(FIRST_FSN).expect("a frame")
}

#[test]
fn device_info_then_the_battery_are_asked_first_and_the_models_rest_once_a_frame_is_heard() {
    let mut earphones = Earphones::of_product("nothing-cmf-buds-2-plus");
    let first = [Query::DeviceInfo, Query::Battery].map(Request::Ask);
    assert_eq!(owed(&earphones), first);
    send_owed(&mut earphones);
    assert!(earphones.to_ask().is_empty());
    hear(&mut earphones, captures::EAR3_BATTERY_ALL);
    let rest = [
        Query::Ring,
        Query::Noise,
        Query::LowLatency,
        Query::InEar,
        Query::Preset,
        Query::Bass,
        Query::Firmware,
    ];
    assert_eq!(owed(&earphones), rest.map(Request::Ask));
    earphones.ask_no_more();
    assert!(earphones.to_ask().is_empty());
}

#[test]
fn a_device_info_answer_asks_no_second_battery_and_the_first_battery_report_is_ready() {
    let mut earphones = Earphones::of_product("");
    send_owed(&mut earphones);
    hear(&mut earphones, captures::BUILT_DEVICE_INFO);
    assert_eq!(earphones.link(), Link::Trying { retries_made: 0 });
    assert!(earphones.to_ask().is_empty());
    hear(&mut earphones, captures::EAR3_BATTERY_PUSH);
    assert_eq!(earphones.link(), Link::Ready);
}

#[test]
fn a_device_that_does_not_list_the_service_is_unsupported() {
    let mut other = Earphones::of_product("nothing-ear");
    other.services_read(&["0000110b-0000-1000-8000-00805f9b34fb".to_string()]);
    assert_eq!(other.view()["link"], "unsupported");
    let mut listed = Earphones::of_product("nothing-ear");
    listed.services_read(&[SERVICE.to_uppercase()]);
    listed.services_read(&[]);
    assert!(listed.wants_a_link());
}

#[test]
fn the_entry_holds_what_the_model_has_and_the_device_reported() {
    let entry = ready("nothing-feraligatr").view();
    assert_eq!(entry["link"], "ready");
    assert_eq!(
        entry["battery"],
        json!({"left": 60, "right": 60, "case": 80, "single": null})
    );
    assert_eq!(entry["noise"]["chosen"], "ambient");
    assert_eq!(entry["anc_strength"]["chosen"], "adaptive");
    assert_eq!(
        entry["anc_strength"]["options"].as_array().map(Vec::len),
        Some(4)
    );
    assert_eq!(entry["switches"], json!({"low_latency": false}));
    assert_eq!(entry["about"][0]["value"], "1.0.1.68");
    for absent in ["eq", "bass_level", "find"] {
        assert_eq!(entry[absent], Value::Null, "{absent}");
    }
    let all = ready("nothing-cmf-buds-2-plus").view();
    assert_eq!(
        all["switches"],
        json!({"low_latency": false, "in_ear": true, "bass": true})
    );
    assert_eq!(all["eq"]["chosen"], "classical");
    assert_eq!(all["bass_level"], json!({"value": 2, "max": 4}));
    assert_eq!(
        all["find"],
        json!({"each": true, "left": false, "right": false})
    );
}

#[test]
fn a_model_shows_no_control_it_is_not_known_to_have_whatever_the_device_sends() {
    let basic = ready("nothing-cmf-buds").view();
    assert_eq!(basic["switches"], json!({"low_latency": false}));
    let unknown = ready("").view();
    assert_eq!(unknown["switches"], json!({}));
    for entry in [basic, unknown] {
        for absent in ["noise", "anc_strength", "eq", "bass_level", "find"] {
            assert_eq!(entry[absent], Value::Null, "{absent}");
        }
    }
    let mut unasked = Earphones::of_product("nothing-cmf-buds");
    hear(&mut unasked, captures::EAR3_BATTERY_BUDS);
    assert_eq!(unasked.view()["switches"], json!({}));
}

#[test]
fn a_battery_report_replaces_the_whole_battery_and_a_part_it_leaves_out_is_unknown() {
    let mut headphones = Earphones::of_product("nothing-cmf-headphone-pro");
    hear(&mut headphones, captures::HEADPHONE_PRO_BATTERY_PUSH);
    assert_eq!(headphones.view()["battery"]["single"], 15);
    let mut buds = Earphones::of_product("nothing-ear");
    hear(&mut buds, captures::BUILT_BATTERY_LEFT_CHARGING);
    assert_eq!(buds.view()["battery"]["left"], 60);
    assert_eq!(buds.view()["charging"]["left"], true);
    assert_eq!(buds.view()["charging"]["right"], false);
    hear(&mut buds, captures::EAR3_BATTERY_RIGHT);
    assert_eq!(
        buds.view()["battery"],
        json!({"left": null, "right": 60, "case": null, "single": null})
    );
    assert_eq!(buds.view()["charging"]["left"], false);
    let mut all = ready("nothing-feraligatr");
    hear(&mut all, captures::EAR3_BATTERY_BUDS);
    assert_eq!(all.view()["battery"]["case"], Value::Null);
    assert_eq!(all.link(), Link::Ready);
}

#[test]
fn a_noise_set_is_the_captured_frame_held_once_sent_and_read_back() {
    let mut earphones = ready("nothing-feraligatr");
    let sets = [
        ("noise", "off", captures::SET_NOISE_OFF),
        ("noise", "ambient", captures::SET_NOISE_TRANSPARENCY),
        ("noise", "anc", captures::SET_NOISE_ADAPTIVE),
        ("anc_strength", "mid", captures::SET_NOISE_MID),
        ("anc_strength", "low", captures::SET_NOISE_LOW),
        ("anc_strength", "high", captures::SET_NOISE_HIGH),
    ];
    for (word, key, expected) in sets {
        assert_eq!(
            sent_bytes(&mut earphones, word, &json!(key)),
            bytes(expected),
            "{key}"
        );
        assert_eq!(owed(&earphones), [Request::Ask(Query::Noise)]);
    }
    assert_eq!(earphones.view()["noise"]["chosen"], "anc");
    assert_eq!(earphones.view()["anc_strength"]["chosen"], "high");
    hear(&mut earphones, captures::EAR3_NOISE_PUSH_OFF);
    assert_eq!(earphones.view()["noise"]["chosen"], "off");
    assert_eq!(earphones.view()["anc_strength"]["chosen"], "high");
}

#[test]
fn noise_cancellation_is_sent_at_a_strength_the_model_offers() {
    let ear1 = ready("nothing-ear-1");
    let high = Request::Set(Setting::Noise(NoiseMode::Cancelling(Strength::High)));
    assert_eq!(set(&ear1, "noise", &json!("anc")), Ok(high));
    assert!(set(&ear1, "anc_strength", &json!("mid")).is_err());
    let entry = ear1.view();
    let options = entry["anc_strength"]["options"].as_array();
    assert_eq!(options.map(Vec::len), Some(3));
    let plain = ready("nothing-cmf-buds-2a");
    assert_eq!(set(&plain, "noise", &json!("anc")), Ok(high));
    assert_eq!(plain.view()["anc_strength"], Value::Null);
    let refused = Refused::NotOnThisModel("anc_strength");
    assert_eq!(set(&plain, "anc_strength", &json!("high")), Err(refused));
}

#[test]
fn the_latency_set_is_the_captured_frame_and_is_held_once_sent() {
    let mut earphones = ready("nothing-cmf-buds-2");
    let on = sent_bytes(&mut earphones, "low_latency", &json!(true));
    assert_eq!(on, bytes(captures::SET_LATENCY_ON));
    assert_eq!(earphones.view()["switches"]["low_latency"], true);
    let off = sent_bytes(&mut earphones, "low_latency", &json!(false));
    assert_eq!(off, bytes(captures::SET_LATENCY_OFF));
    assert_eq!(earphones.view()["switches"]["low_latency"], false);
}

#[test]
fn the_bass_switch_keeps_the_level_and_the_level_keeps_the_switch() {
    let mut earphones = ready("nothing-cmf-buds-2a");
    let third = BassStep::of_index(2).expect("a step");
    let off = Setting::Bass {
        on: false,
        step: third,
    };
    assert_eq!(
        set(&earphones, "bass", &json!(false)),
        Ok(Request::Set(off))
    );
    let last = BassStep::of_index(4).expect("a step");
    let deeper = Setting::Bass {
        on: true,
        step: last,
    };
    assert_eq!(
        set(&earphones, "bass_level", &json!(4)),
        Ok(Request::Set(deeper))
    );
    assert!(set(&earphones, "bass_level", &json!(5)).is_err());
    earphones.reported.bass = Some(Bass {
        on: false,
        level: 5,
    });
    assert_eq!(earphones.view()["bass_level"]["value"], Value::Null);
    let refused = Refused::NotReported("bass_level");
    assert_eq!(set(&earphones, "bass", &json!(true)), Err(refused));
}

#[test]
fn a_set_is_refused_with_its_cause() {
    let connecting = Earphones::of_product("nothing-ear");
    assert_eq!(
        set(&connecting, "noise", &json!("off")),
        Err(Refused::NotReady)
    );
    let mut quiet = Earphones::of_product("nothing-ear");
    hear(&mut quiet, captures::EAR3_BATTERY_BUDS);
    let unreported = Refused::NotReported("low_latency");
    assert_eq!(set(&quiet, "low_latency", &json!(true)), Err(unreported));
    let ear = ready("nothing-ear");
    for word in ["in_ear", "eq", "bass", "bass_level", "ring_left"] {
        assert_eq!(
            set(&ear, word, &json!(true)),
            Err(Refused::NotOnThisModel(word))
        );
    }
    assert!(matches!(
        set(&ear, "noise", &json!("loud")),
        Err(Refused::BadValue { .. })
    ));
    assert!(matches!(
        set(&ear, "low_latency", &json!(1)),
        Err(Refused::BadValue { .. })
    ));
}

#[test]
fn a_lost_link_forgets_what_was_heard_and_asked() {
    let mut earphones = ready("nothing-feraligatr");
    earphones.link_lost(Instant::now());
    let entry = earphones.view();
    assert_eq!(entry["link"], "connecting");
    assert_eq!(entry["battery"]["left"], Value::Null);
    assert_eq!(entry["noise"], Value::Null);
    assert!(earphones.to_ask().is_empty());
    earphones.set_link(Link::Trying { retries_made: 1 });
    assert_eq!(earphones.to_ask().len(), 2);
}

#[test]
fn every_request_every_model_can_make_is_framed_and_passes_the_never_sent_check() {
    let values = [json!(true), json!(false), json!(0), json!(4)];
    let keys = ["off", "anc", "ambient", "high", "mid", "low", "adaptive"];
    let presets = Preset::ALL.map(Preset::key);
    let values: Vec<Value> = keys
        .iter()
        .chain(&presets)
        .map(|key| json!(key))
        .chain(values)
        .collect();
    for product in EVERY_PRODUCT {
        let earphones = ready(product);
        let sets = Control::ALL.into_iter().flat_map(|control| {
            let made = values
                .iter()
                .filter_map(|value| earphones.set_request(control, value).ok());
            made.collect::<Vec<Numbered>>()
        });
        let rings = [true, false]
            .into_iter()
            .filter_map(|on| earphones.ring_request(on).ok());
        let asks = earphones.queries().into_iter().map(Request::Ask);
        let asks = earphones.reported.sets.numbered(asks);
        for numbered in sets.chain(rings).chain(asks) {
            let frame = Earphones::framed(numbered).expect("a request that may be sent");
            assert!(!Earphones::never_sent(&frame), "{product} {numbered:?}");
        }
    }
}

#[test]
fn control_knows_every_control_word_and_no_other() {
    for control in Control::ALL {
        assert_eq!(Earphones::control(control.word()), Some(control));
    }
    for word in ["", "ring", "retry", "anc_level", "codec", "dual_connection"] {
        assert_eq!(Earphones::control(word), None, "{word}");
    }
}
