use serde_json::Value;
use serde_json::json;
use tokio::time::Instant;

use super::*;
use crate::captures;
use crate::model::Kind;

mod gating;
mod sets;
mod timing;

const FUNCTION_NOT_SUPPORTED: u8 = 4;
const MODE_RESULT: &str = "1f 03 06 00";
const MODE_QUIET: &str = "1f 03 03 01 00";
const QC35_ANSWERS: [&str; 7] = [
    captures::QC35_VERSION,
    captures::QC35_BATTERY,
    captures::QC35_ANR,
    captures::SELF_VOICE_MEDIUM,
    captures::NC700_AUTO_OFF,
    captures::QC35_SHORTCUT,
    captures::QC35_PROMPTS,
];
const NC700_ANSWERS: [&str; 9] = [
    captures::QC45_VERSION,
    captures::NC700_NOTIFICATIONS,
    captures::QC45_BATTERY,
    captures::NC700_CNC_OFF,
    captures::NC700_EQ,
    captures::NC700_MULTIPOINT,
    captures::SELF_VOICE_MEDIUM,
    captures::NC700_AUTO_OFF,
    captures::NC700_SHORTCUT,
];
const QC45_ANSWERS: [&str; 8] = [
    captures::QC45_VERSION,
    captures::QC45_BATTERY,
    captures::QC45_MODE_AWARE,
    captures::QC45_MODE_TABLE,
    captures::ULTRA2_CNC,
    captures::ULTRA2_EQ,
    captures::ULTRA2_MULTIPOINT_ON,
    captures::SELF_VOICE_MEDIUM,
];

fn hear(headset: &mut Headset, hex: &str) {
    for frame in captures::frames_in(hex) {
        headset.received(&Message::Frame(frame));
    }
}

fn ask(headset: &mut Headset) -> Vec<Request> {
    let asked = headset.to_ask();
    for request in &asked {
        headset.sent(*request);
    }
    asked
}

fn answer(headset: &mut Headset, request: Request, answers: &[&str]) {
    let address = request.address();
    let begins_there = |hex: &&&str| {
        let frames = captures::frames_in(hex);
        frames.first().is_some_and(|frame| frame.address == address)
    };
    match answers.iter().find(begins_there) {
        Some(hex) => hear(headset, hex),
        None => headset.received(&Message::Frame(Frame {
            address,
            operator: Operator::Error,
            payload: vec![FUNCTION_NOT_SUPPORTED],
        })),
    }
}

fn linked(model: Model, answers: &[&str]) -> Headset {
    let mut headset = Headset::connecting(model);
    loop {
        let asked = ask(&mut headset);
        if asked.is_empty() {
            return headset;
        }
        for request in asked {
            answer(&mut headset, request, answers);
        }
    }
}

fn set(headset: &mut Headset, control: Control, value: &Value) -> Request {
    let request = headset.set_request(control, value).expect("a set it takes");
    headset.sent(request);
    request
}

#[test]
fn the_version_is_asked_first_and_the_next_question_waits_for_its_answer() {
    let mut headset = Headset::connecting(Model::Qc45);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Version)]);
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, captures::QC35_UNASKED);
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, captures::QC45_VERSION);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Product)]);
    assert_eq!(headset.view()["link"], "connecting");
}

#[test]
fn the_link_is_ready_once_the_battery_question_is_answered() {
    let mut headset = Headset::connecting(Model::Unknown);
    for answered in [captures::QC45_VERSION, captures::ULTRA2_PRODUCT] {
        ask(&mut headset);
        hear(&mut headset, answered);
        assert_eq!(headset.view()["link"], "connecting");
    }
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Battery)]);
    hear(&mut headset, captures::QC45_BATTERY);
    let view = headset.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"]["single"], 100);
}

#[test]
fn a_battery_question_answered_with_an_error_still_makes_the_link_ready() {
    let headset = linked(Model::Unknown, &[captures::QC45_VERSION]);
    let view = headset.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"]["single"], Value::Null);
    assert_eq!(view["about"], json!([]));
}

#[test]
fn the_product_id_the_device_reports_replaces_the_model_it_was_taken_for() {
    let answers = [captures::ULTRA2_PRODUCT, captures::ULTRA2_MULTIPOINT_ON];
    let headset = linked(Model::Unknown, &answers);
    assert_eq!(headset.view()["switches"], json!({"multipoint": true}));
    let kept = linked(Model::Qc35, &["00 03 03 03 bc 59 01"]);
    assert_eq!(kept.access(Control::Anr), Access::Write);
}

#[test]
fn the_700_is_asked_to_turn_notifications_on_before_anything_is_read() {
    let mut headset = Headset::connecting(Model::Nc700);
    let mut asked = Vec::new();
    for _ in 0..4 {
        let requests = ask(&mut headset);
        for request in &requests {
            answer(&mut headset, *request, &NC700_ANSWERS);
        }
        asked.extend(requests);
    }
    let order = [
        Question::Version,
        Question::Product,
        Question::Notifications,
        Question::Battery,
    ];
    assert_eq!(asked, order.map(Request::Ask));
}

#[test]
fn bytes_that_are_not_bmap_turn_the_device_unsupported_for_good() {
    let mut headset = Headset::connecting(Model::Qc45);
    ask(&mut headset);
    headset.received(&Message::NotBmap);
    assert_eq!(headset.view()["link"], "unsupported");
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, captures::QC45_VERSION);
    hear(&mut headset, captures::QC45_BATTERY);
    assert_eq!(headset.view()["link"], "unsupported");
    assert!(!headset.keep_arriving_socket());
    let refused = headset.set_request(Control::Mode, &json!("quiet"));
    assert_eq!(refused, Err(Refused::UnsupportedModel));
}

#[test]
fn a_speaker_turns_unsupported_when_its_services_are_read_and_headphones_do_not() {
    let mut speaker = Headset::of_product("bose-soundlink-flex");
    speaker.services_read(&[]);
    assert_eq!(speaker.view()["link"], "unsupported");
    assert_eq!(speaker.view()["noun"], "speaker");
    let mut headphones = Headset::of_product("bose-quietcomfort-45");
    headphones.services_read(&[]);
    assert!(headphones.wants_a_link());
    assert_eq!(headphones.view()["noun"], "headphones");
}

#[test]
fn a_lost_link_forgets_what_was_heard_and_the_next_one_asks_from_the_start() {
    let mut headset = linked(Model::Qc35, &QC35_ANSWERS);
    headset.sent(Request::Anr(2));
    hear(&mut headset, captures::QC35_ANR_REFUSED);
    assert_eq!(headset.view()["anr"]["chosen"], "mode_1");
    headset.link_lost(Instant::now());
    let view = headset.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["anr"], Value::Null);
    assert_eq!(view["refused"], Value::Null);
    assert_eq!(view["battery"]["single"], Value::Null);
    assert!(headset.to_ask().is_empty());
    assert!(headset.keep_arriving_socket());
    assert_eq!(headset.to_ask(), [Request::Ask(Question::Version)]);
}

#[test]
fn asking_no_more_gives_up_the_questions_until_the_next_link() {
    let mut headset = Headset::connecting(Model::Qc45);
    assert!(!headset.to_ask().is_empty());
    headset.ask_no_more();
    assert!(headset.to_ask().is_empty());
    headset.link_lost(Instant::now());
    assert!(headset.keep_arriving_socket());
    assert!(!headset.to_ask().is_empty());
}

#[test]
fn control_knows_every_control_word_and_no_other() {
    for control in Control::ALL {
        assert_eq!(Headset::control(control.word()), Some(control));
    }
    for word in ["", "eq", "ring", "retry", "noise", "spatial", "auto_pause"] {
        assert_eq!(Headset::control(word), None, "{word}");
    }
}

#[test]
fn there_is_no_ring_and_the_view_never_rings() {
    let headset = linked(Model::Qc45, &QC45_ANSWERS);
    assert_eq!(
        headset.ring_request(true),
        Err(Refused::NotOnThisModel("ring"))
    );
    assert_eq!(headset.view()["ringing"], false);
    assert_eq!(headset.view(), headset.entry());
}

#[test]
fn earbuds_show_each_bud_and_the_case_and_say_earbuds() {
    let answers = [captures::ULTRA2_EARBUDS_BATTERY];
    let view = linked(Model::Unreported(Kind::Earbuds), &answers).view();
    let battery = json!({"single": null, "left": 60, "right": 60, "case": 80});
    assert_eq!(view["battery"], battery);
    assert_eq!(view["noun"], "earbuds");
    let charging = json!({"single": false, "left": false, "right": false, "case": false});
    assert_eq!(view["charging"], charging);
}

#[test]
fn headphones_show_their_one_battery_level_as_single() {
    let view = linked(Model::Qc45, &QC45_ANSWERS).view();
    let battery = json!({"single": 100, "left": null, "right": null, "case": null});
    assert_eq!(view["battery"], battery);
    assert_eq!(view["charging"]["single"], false);
}
