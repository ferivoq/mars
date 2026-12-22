use std::time::Duration;

use mars_ext_accessory::Retry;
use tokio::time;

use super::*;
use crate::headset::asking::ANSWER_WITHIN;
use crate::headset::asking::FIRST_ANSWER_WITHIN;
use crate::headset::switching::READ_AFTER;
use crate::headset::switching::READ_AGAIN_AFTER;

const VERSION: [Request; 1] = [Request::Ask(Question::Version)];
const MODE: [Request; 1] = [Request::Ask(Question::Mode)];

async fn wake_after(headset: &mut Headset, wait: Duration) {
    let due = Instant::now() + wait;
    assert_eq!(headset.wake_at(), Some(due));
    time::advance(wait).await;
    headset.woke(Instant::now());
}

async fn hears_nothing_on_this_try(headset: &mut Headset) {
    assert_eq!(ask(headset), VERSION);
    wake_after(headset, FIRST_ANSWER_WITHIN).await;
    assert_eq!(headset.view()["link"], "connecting");
    assert_eq!(ask(headset), VERSION);
    wake_after(headset, FIRST_ANSWER_WITHIN).await;
}

#[tokio::test(start_paused = true)]
async fn a_silent_channel_is_asked_twice_and_then_the_link_ends_as_not_answering() {
    let mut headset = Headset::connecting(Model::Qc45);
    hears_nothing_on_this_try(&mut headset).await;
    let Link::Waiting {
        retries_made: 0,
        retry_at,
    } = headset.link()
    else {
        panic!("a link that waits for its first retry");
    };
    assert_eq!(headset.wake_at(), None);
    assert!(headset.to_ask().is_empty());
    hear(&mut headset, captures::QC45_VERSION);
    hear(&mut headset, captures::QC45_BATTERY);
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.view()["battery"]["single"], Value::Null);
    time::advance(retry_at - Instant::now()).await;
    assert!(headset.begin_retry_if_due(Instant::now()));
    assert_eq!(headset.to_ask(), VERSION);
}

#[tokio::test(start_paused = true)]
async fn a_channel_that_stays_silent_through_the_retries_ends_as_failed() {
    let mut headset = Headset::connecting(Model::Qc45);
    hears_nothing_on_this_try(&mut headset).await;
    while let Link::Waiting { retry_at, .. } = headset.link() {
        assert_eq!(headset.view()["link"], "connecting");
        time::advance(retry_at - Instant::now()).await;
        assert!(headset.begin_retry_if_due(Instant::now()));
        hears_nothing_on_this_try(&mut headset).await;
    }
    assert_eq!(headset.link(), Link::Failed);
    assert_eq!(headset.view()["link"], "failed");
    assert_eq!(headset.wake_at(), None);
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.retry(), Ok(Retry::Begun));
    assert_eq!(headset.to_ask(), VERSION);
}

#[tokio::test(start_paused = true)]
async fn the_first_question_answered_on_its_second_asking_carries_the_round_on() {
    let mut headset = Headset::connecting(Model::Qc45);
    assert_eq!(ask(&mut headset), VERSION);
    time::advance(FIRST_ANSWER_WITHIN / 2).await;
    headset.woke(Instant::now());
    assert!(headset.to_ask().is_empty());
    wake_after(&mut headset, FIRST_ANSWER_WITHIN / 2).await;
    assert_eq!(ask(&mut headset), VERSION);
    hear(&mut headset, captures::QC45_VERSION);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Product)]);
    assert_eq!(headset.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
    assert_eq!(headset.view()["link"], "connecting");
}

#[tokio::test(start_paused = true)]
async fn a_question_never_answered_is_passed_over_and_the_round_goes_on() {
    let mut headset = Headset::connecting(Model::Qc45);
    ask(&mut headset);
    hear(&mut headset, captures::QC45_VERSION);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Product)]);
    assert!(headset.to_ask().is_empty());
    wake_after(&mut headset, ANSWER_WITHIN).await;
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Battery)]);
    assert_eq!(headset.view()["link"], "connecting");
    wake_after(&mut headset, ANSWER_WITHIN).await;
    let view = headset.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"]["single"], Value::Null);
    assert_eq!(ask(&mut headset), [Request::Ask(Question::Firmware)]);
    hear(&mut headset, captures::QC45_BATTERY);
    assert_eq!(headset.view()["battery"]["single"], 100);
    hear(&mut headset, captures::ULTRA2_FIRMWARE);
    assert_eq!(ask(&mut headset), MODE);
    assert_eq!(headset.view()["about"][0]["value"], "8.2.20+g34cf029");
}

#[test]
fn a_round_that_is_all_answered_leaves_no_time_to_wake_at() {
    let headset = linked(Model::Qc45, &QC45_ANSWERS);
    assert_eq!(headset.view()["link"], "ready");
    assert_eq!(headset.wake_at(), None);
    let mut speaker = Headset::of_product("bose-soundlink-flex");
    ask(&mut speaker);
    speaker.services_read(&[]);
    assert_eq!(speaker.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_mode_switch_answered_with_processing_is_read_back_a_moment_later() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    set(&mut headset, Control::Mode, &json!("quiet"));
    hear(&mut headset, captures::QC45_MODE_PROCESSING);
    assert!(headset.to_ask().is_empty());
    wake_after(&mut headset, READ_AFTER).await;
    assert_eq!(ask(&mut headset), MODE);
    assert_eq!(headset.view()["mode"]["chosen"], "aware");
    hear(&mut headset, MODE_QUIET);
    assert_eq!(headset.view()["mode"]["chosen"], "quiet");
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_read_back_that_still_shows_the_old_mode_is_made_once_more_and_no_further() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    set(&mut headset, Control::Mode, &json!("quiet"));
    hear(&mut headset, captures::QC45_MODE_PROCESSING);
    wake_after(&mut headset, READ_AFTER).await;
    assert_eq!(ask(&mut headset), MODE);
    hear(&mut headset, captures::QC45_MODE_AWARE);
    assert!(headset.to_ask().is_empty());
    wake_after(&mut headset, READ_AGAIN_AFTER).await;
    assert_eq!(ask(&mut headset), MODE);
    hear(&mut headset, captures::QC45_MODE_AWARE);
    assert_eq!(headset.view()["mode"]["chosen"], "aware");
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_mode_switch_nothing_answers_is_read_back_all_the_same() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    set(&mut headset, Control::Mode, &json!("quiet"));
    assert!(headset.to_ask().is_empty());
    wake_after(&mut headset, ANSWER_WITHIN).await;
    assert_eq!(ask(&mut headset), MODE);
    hear(&mut headset, MODE_QUIET);
    assert_eq!(headset.view()["mode"]["chosen"], "quiet");
    assert_eq!(headset.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_mode_switch_the_headphones_refuse_is_not_read_back() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    set(&mut headset, Control::Mode, &json!("quiet"));
    hear(&mut headset, "1f 03 04 01 0a");
    let message = "The headphones can't change this right now";
    let refused = json!({"control": "mode", "message": message});
    assert_eq!(headset.view()["refused"], refused);
    assert_eq!(headset.wake_at(), None);
    assert!(headset.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_read_back_never_answered_is_given_up_and_a_later_switch_is_read_back_again() {
    let mut headset = linked(Model::Qc45, &QC45_ANSWERS);
    set(&mut headset, Control::Mode, &json!("quiet"));
    hear(&mut headset, MODE_RESULT);
    assert_eq!(ask(&mut headset), MODE);
    wake_after(&mut headset, ANSWER_WITHIN).await;
    assert!(headset.to_ask().is_empty());
    assert_eq!(headset.wake_at(), None);
    assert_eq!(headset.view()["link"], "ready");
    set(&mut headset, Control::Mode, &json!("quiet"));
    hear(&mut headset, MODE_RESULT);
    assert_eq!(ask(&mut headset), MODE);
}
