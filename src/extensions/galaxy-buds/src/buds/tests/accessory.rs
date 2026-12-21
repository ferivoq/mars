use serde_json::json;
use tokio::time::Instant;

use super::*;
use crate::captures::BUDS_FE_EXTENDED_STATUS;
use crate::captures::BUDS2_EXTENDED_STATUS;
use crate::captures::BUDS2_PRO_EXTENDED_STATUS;

const SERVICE_BEFORE_ID: &str = "d908aab5-7a90-4cbe-8641-86a553db";
const OTHER_SERVICE: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const ALL_MODELS: [u16; 6] = [BUDS2, BUDS2_PRO, BUDS_FE, BUDS3_PRO, BUDS4, BUDS4_PRO];
const CAPTURED: [(u16, &[u8]); 4] = [
    (BUDS2, BUDS2_EXTENDED_STATUS),
    (BUDS2_PRO, BUDS2_PRO_EXTENDED_STATUS),
    (BUDS_FE, BUDS_FE_EXTENDED_STATUS),
    (BUDS4_PRO, BUDS4_PRO_EXTENDED_STATUS),
];

fn uuids_of(model: u16) -> Vec<String> {
    vec![
        OTHER_SERVICE.to_string(),
        format!("{SERVICE_BEFORE_ID}{model:04x}"),
    ]
}

fn every_request(buds: &Buds) -> Vec<Request> {
    let controls = every_control();
    let sets = controls
        .iter()
        .filter_map(|(control, value)| buds.set_request(*control, value).ok());
    let asks = Detail::ALL.iter().copied().map(Request::Ask);
    sets.chain(asks)
        .chain([Request::RingStart, Request::RingStop])
        .collect()
}

#[test]
fn the_model_id_among_the_uuids_gives_that_models_controls() {
    for model in ALL_MODELS {
        let mut buds = Buds::of_product("");
        buds.services_read(&uuids_of(model));
        assert_eq!(buds.view(), connecting(model).view(), "{model:#06x}");
        assert!(buds.wants_a_link(), "{model:#06x}");
    }
}

#[test]
fn a_model_on_another_transport_turns_unsupported_once_its_services_are_read() {
    let mut buds = Buds::of_product("");
    assert_eq!(buds.view()["link"], "connecting");
    buds.services_read(&uuids_of(BUDS_PRO));
    assert_eq!(buds.view()["link"], "unsupported");
    assert!(!buds.wants_a_link());
}

#[test]
fn with_no_model_id_among_the_uuids_the_product_decides_the_model() {
    let mut known = Buds::of_product("samsung-galaxy-buds4-pro");
    known.services_read(&[OTHER_SERVICE.to_string()]);
    assert_eq!(known.view(), connecting(BUDS4_PRO).view());
    let mut unknown = Buds::of_product("samsung-galaxy-buds-not-yet");
    unknown.services_read(&[]);
    assert_eq!(unknown.view()["link"], "unsupported");
}

#[test]
fn control_knows_every_control_word_and_no_other() {
    for (control, _) in every_control() {
        assert_eq!(Buds::control(control.word()), Some(control));
    }
    for word in ["", "noise_cycle", "touch_hold", "ring", "retry", "model"] {
        assert_eq!(Buds::control(word), None, "{word}");
    }
}

#[test]
fn nothing_is_asked_before_the_buds4_pro_report_and_the_three_details_after() {
    let mut buds = connecting(BUDS4_PRO);
    assert!(buds.to_ask().is_empty());
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    let asked: Vec<Request> = Detail::ALL.iter().copied().map(Request::Ask).collect();
    assert_eq!(buds.to_ask(), asked);
    for request in asked {
        buds.sent(request);
    }
    assert!(buds.to_ask().is_empty());
}

#[test]
fn asking_no_more_gives_up_the_details_until_the_next_link() {
    let mut buds = ready(BUDS4_PRO);
    assert_eq!(buds.to_ask().len(), Detail::ALL.len());
    buds.ask_no_more();
    assert!(buds.to_ask().is_empty());
    buds.link_lost(Instant::now());
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(buds.to_ask().len(), Detail::ALL.len());
}

#[test]
fn a_model_without_details_asks_for_nothing() {
    for model in [BUDS2, BUDS_FE, BUDS3_PRO] {
        let buds = ready(model);
        assert!(buds.to_ask().is_empty(), "{model:#06x}");
    }
}

#[test]
fn every_request_a_ready_buds_can_make_is_framed_and_passes_the_never_sent_check() {
    for (model, capture) in CAPTURED {
        let requests = every_request(&ready_with(model, capture));
        assert!(
            requests
                .iter()
                .any(|request| matches!(request, Request::Set(_))),
            "{model:#06x}"
        );
        for request in requests {
            let frame = Buds::framed(request).expect("a request that may be sent");
            assert!(!Buds::never_sent(&frame), "{model:#06x} {request:?}");
        }
    }
}

#[test]
fn a_frame_with_an_id_on_the_never_sent_list_or_no_whole_frame_is_never_sent() {
    assert!(Buds::never_sent(&frame::encoded(0xd4, &[])));
    assert!(Buds::never_sent(&frame::encoded(0x22, &[0])));
    assert!(Buds::never_sent(&[0xfd, 0x03]));
    assert!(Buds::never_sent(&[]));
    let ring = Buds::framed(Request::RingStart).expect("a request that may be sent");
    assert!(!Buds::never_sent(&ring));
}

#[test]
fn the_view_the_base_publishes_is_the_entry_of_the_topic() {
    let buds = ready(BUDS4_PRO);
    assert_eq!(buds.view(), buds.entry());
    assert_eq!(buds.view()["link"], json!("ready"));
}
