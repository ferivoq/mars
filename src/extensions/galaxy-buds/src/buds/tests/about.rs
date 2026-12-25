use serde_json::json;
use tokio::time::Instant;

use super::*;

fn answer(detail: Detail, left: Option<&str>, right: Option<&str>) -> Heard {
    Heard::Answered(Answer {
        detail,
        left: left.map(String::from),
        right: right.map(String::from),
    })
}

fn ask_every_detail(buds: &mut Buds) {
    for detail in buds.details_to_ask() {
        buds.sent(Request::Ask(detail));
    }
}

#[test]
fn the_three_details_are_asked_once_the_buds_are_ready_and_once_a_link() {
    let mut buds = connecting(BUDS4_PRO);
    assert!(buds.details_to_ask().is_empty());
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(
        buds.details_to_ask(),
        [
            Detail::ModelNumber,
            Detail::SerialNumber,
            Detail::SoftwareVersion
        ]
    );
    buds.sent(Request::Ask(Detail::ModelNumber));
    assert_eq!(
        buds.details_to_ask(),
        [Detail::SerialNumber, Detail::SoftwareVersion]
    );
    ask_every_detail(&mut buds);
    assert!(buds.details_to_ask().is_empty());
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert!(buds.details_to_ask().is_empty());
}

#[test]
fn details_given_up_on_are_not_asked_again_on_the_same_link() {
    let mut buds = ready(BUDS4_PRO);
    buds.sent(Request::Ask(Detail::ModelNumber));
    buds.ask_no_more();
    assert!(buds.details_to_ask().is_empty());
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert!(buds.details_to_ask().is_empty());
    let now = Instant::now();
    buds.link_lost(now);
    let retry_at = buds.next_deadline().expect("a retry to wait for");
    assert!(buds.begin_retry_if_due(retry_at));
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(buds.details_to_ask().len(), Detail::ALL.len());
}

#[test]
fn a_new_link_asks_again_and_shows_nothing_of_the_old_answers() {
    let mut buds = ready(BUDS4_PRO);
    ask_every_detail(&mut buds);
    buds.heard(answer(Detail::SerialNumber, Some("R3AB12CDEFG"), None));
    assert_eq!(buds.view()["about"][0]["value"], "R3AB12CDEFG");
    let now = Instant::now();
    buds.link_lost(now);
    assert_eq!(buds.view()["about"], json!([]));
    assert!(buds.details_to_ask().is_empty());
    let retry_at = buds.next_deadline().expect("a retry to wait for");
    assert!(buds.begin_retry_if_due(retry_at));
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(buds.details_to_ask().len(), Detail::ALL.len());
}

#[test]
fn only_the_buds4_models_are_asked_about_themselves() {
    for model in [BUDS2, BUDS2_PRO, BUDS_FE, BUDS3_PRO] {
        let buds = ready(model);
        assert!(buds.details_to_ask().is_empty(), "{model:#06x}");
        assert_eq!(buds.view()["about"], Value::Null, "{model:#06x}");
    }
    for model in [BUDS4, BUDS4_PRO] {
        let buds = ready(model);
        assert_eq!(buds.details_to_ask().len(), Detail::ALL.len());
        assert_eq!(buds.view()["about"], json!([]), "{model:#06x}");
    }
}

#[test]
fn answers_are_listed_in_one_order_with_a_line_a_side_only_where_the_sides_differ() {
    let mut buds = ready(BUDS4_PRO);
    buds.heard(answer(
        Detail::SoftwareVersion,
        Some("R640XXU0AYL1"),
        Some("R640XXU0AYK3"),
    ));
    buds.heard(answer(Detail::SerialNumber, None, Some("R3AB12CDEFH")));
    buds.heard(answer(
        Detail::ModelNumber,
        Some("SM-R640N"),
        Some("SM-R640N"),
    ));
    assert_eq!(
        buds.view()["about"],
        json!([
            {"key": "model_number", "name": "Model number", "value": "SM-R640N"},
            {"key": "serial_number", "name": "Serial number", "value": "R3AB12CDEFH"},
            {
                "key": "software_version_left",
                "name": "Software version (left)",
                "value": "R640XXU0AYL1",
            },
            {
                "key": "software_version_right",
                "name": "Software version (right)",
                "value": "R640XXU0AYK3",
            },
        ])
    );
}

#[test]
fn a_later_answer_replaces_the_earlier_one_and_an_empty_one_shows_no_line() {
    let mut buds = ready(BUDS4_PRO);
    buds.heard(answer(Detail::SerialNumber, Some("R3AB12CDEFG"), None));
    buds.heard(answer(Detail::SerialNumber, Some("R3AB12CDEFH"), None));
    buds.heard(answer(Detail::ModelNumber, None, None));
    assert_eq!(
        buds.view()["about"],
        json!([{"key": "serial_number", "name": "Serial number", "value": "R3AB12CDEFH"}])
    );
}
