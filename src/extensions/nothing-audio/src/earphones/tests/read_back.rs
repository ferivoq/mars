use serde_json::json;

use super::*;

#[test]
fn a_set_owes_its_read_back_at_once_and_its_acknowledgement_asks_nothing_more() {
    let mut earphones = ready("nothing-cmf-buds-2");
    assert!(earphones.to_ask().is_empty());
    let set = write(&mut earphones, "low_latency", &json!(true));
    let read_back = Request::Ask(Query::LowLatency);
    assert_eq!(owed(&earphones), [read_back]);
    assert_eq!(
        read_back.frame(FIRST_FSN),
        Ok(bytes(captures::ASK_LOW_LATENCY))
    );
    send_owed(&mut earphones);
    assert!(earphones.to_ask().is_empty());
    hear_built(&mut earphones, 0x7040, set.fsn, &[0x01]);
    assert!(earphones.to_ask().is_empty());
    assert_eq!(earphones.view()["switches"]["low_latency"], true);
    hear(&mut earphones, captures::LATENCY_OFF);
    assert_eq!(earphones.view()["switches"]["low_latency"], false);
    assert_eq!(earphones.wake_at(), None);
}

#[test]
fn a_set_without_a_capture_is_held_only_once_the_device_reports_it() {
    let mut earphones = ready("nothing-cmf-buds-2-plus");
    sent_bytes(&mut earphones, "in_ear", &json!(false));
    sent_bytes(&mut earphones, "eq", &json!("rock"));
    sent_bytes(&mut earphones, "bass", &json!(false));
    let entry = earphones.view();
    assert_eq!(entry["switches"]["in_ear"], true);
    assert_eq!(entry["switches"]["bass"], true);
    assert_eq!(entry["eq"]["chosen"], "classical");
    let read_back = [Query::InEar, Query::Preset, Query::Bass].map(Request::Ask);
    assert_eq!(owed(&earphones), read_back);
    hear(&mut earphones, captures::BUILT_IN_EAR_OFF);
    hear(&mut earphones, captures::BUILT_BASS_OFF_FIRST_STEP);
    assert_eq!(earphones.view()["switches"]["in_ear"], false);
    assert_eq!(earphones.view()["bass_level"]["value"], 0);
}
