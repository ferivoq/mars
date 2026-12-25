use mars_ext_accessory::Link;
use tokio::time;
use tokio::time::Instant;

use super::*;
use crate::soundcore::question::ANSWER_WITHIN;
use crate::soundcore::question::ASKED_AT_MOST;

fn asked() -> Soundcore {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    assert_eq!(accessory.to_ask(), [Request::AskState]);
    accessory.sent(Request::AskState);
    accessory
}

async fn leave_unanswered(accessory: &mut Soundcore) {
    for _ in 0..ASKED_AT_MOST {
        for request in accessory.to_ask() {
            accessory.sent(request);
        }
        time::advance(ANSWER_WITHIN).await;
        accessory.woke(Instant::now());
    }
}

async fn begin_the_retry(accessory: &mut Soundcore) {
    let retry_at = accessory.next_deadline().expect("a retry to come");
    time::advance(retry_at - Instant::now()).await;
    assert!(accessory.begin_retry_if_due(Instant::now()));
}

#[test]
fn no_answer_is_waited_for_before_the_state_is_asked() {
    let accessory = connected("", LIBERTY_4_NC_SERVICE);
    assert_eq!(accessory.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn an_asked_state_has_a_time_to_be_answered_by() {
    let accessory = asked();
    assert_eq!(accessory.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
    assert!(accessory.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn waking_before_the_answer_is_due_changes_nothing() {
    let mut accessory = asked();
    let due = accessory.wake_at();
    time::advance(ANSWER_WITHIN / 2).await;
    accessory.woke(Instant::now());
    assert_eq!(accessory.wake_at(), due);
    assert!(accessory.to_ask().is_empty());
    assert!(accessory.wants_a_link());
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_state_is_asked_for_once_more() {
    let mut accessory = asked();
    time::advance(ANSWER_WITHIN).await;
    accessory.woke(Instant::now());
    assert_eq!(accessory.wake_at(), None);
    assert!(accessory.wants_a_link());
    assert_eq!(accessory.to_ask(), [Request::AskState]);
    accessory.sent(Request::AskState);
    assert_eq!(accessory.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
    assert!(accessory.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_state_asked_twice_and_never_answered_loses_the_link() {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    push(&mut accessory, command::BATTERY_LEVEL, &[1, 1]);
    leave_unanswered(&mut accessory).await;
    assert!(matches!(
        accessory.link(),
        Link::Waiting {
            retries_made: 0,
            ..
        }
    ));
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.wake_at(), None);
    assert_eq!(accessory.view()["link"], "connecting");
    assert_eq!(accessory.view()["battery"]["left"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn the_try_after_a_lost_link_asks_twice_again() {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    leave_unanswered(&mut accessory).await;
    begin_the_retry(&mut accessory).await;
    assert_eq!(accessory.to_ask(), [Request::AskState]);
    accessory.sent(Request::AskState);
    time::advance(ANSWER_WITHIN).await;
    accessory.woke(Instant::now());
    assert!(accessory.wants_a_link());
    assert_eq!(accessory.to_ask(), [Request::AskState]);
}

#[tokio::test(start_paused = true)]
async fn a_device_that_never_answers_fails_once_the_retries_are_used_up() {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    leave_unanswered(&mut accessory).await;
    while accessory.next_deadline().is_some() {
        assert_eq!(accessory.view()["link"], "connecting");
        begin_the_retry(&mut accessory).await;
        leave_unanswered(&mut accessory).await;
    }
    assert_eq!(accessory.link(), Link::Failed);
    assert_eq!(accessory.wake_at(), None);
    assert_eq!(accessory.next_deadline(), None);
}

#[tokio::test(start_paused = true)]
async fn an_answer_in_time_stops_the_wait() {
    let mut accessory = asked();
    time::advance(ANSWER_WITHIN / 2).await;
    hear(&mut accessory, LIBERTY_4_NC_STATE);
    assert_eq!(accessory.wake_at(), None);
    time::advance(ANSWER_WITHIN).await;
    accessory.woke(Instant::now());
    assert_eq!(accessory.view()["link"], "ready");
    assert!(accessory.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_answer_to_the_second_ask_makes_the_link_ready() {
    let mut accessory = asked();
    time::advance(ANSWER_WITHIN).await;
    accessory.woke(Instant::now());
    accessory.sent(Request::AskState);
    hear(&mut accessory, LIBERTY_4_NC_STATE);
    assert_eq!(accessory.view()["link"], "ready");
    assert_eq!(accessory.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_push_is_no_answer() {
    let mut accessory = asked();
    let due = accessory.wake_at();
    push(&mut accessory, command::BATTERY_LEVEL, &[1, 1]);
    assert_eq!(accessory.wake_at(), due);
}

#[tokio::test(start_paused = true)]
async fn a_link_lost_while_waiting_stops_the_wait() {
    let mut accessory = asked();
    accessory.link_lost(Instant::now());
    assert_eq!(accessory.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_question_the_socket_does_not_take_loses_the_link_at_the_next_wake() {
    let mut accessory = connected(LIFE_Q30_PRODUCT, SERIAL_PORT_SERVICE);
    accessory.ask_no_more();
    assert!(accessory.to_ask().is_empty());
    assert_eq!(accessory.wake_at(), Some(Instant::now()));
    accessory.woke(Instant::now());
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.wake_at(), None);
    assert_eq!(accessory.view()["link"], "connecting");
}

#[test]
fn asking_no_more_of_a_ready_link_keeps_it() {
    let mut accessory = liberty_4_nc();
    accessory.ask_no_more();
    assert_eq!(accessory.wake_at(), None);
    assert_eq!(accessory.view()["link"], "ready");
    assert_eq!(accessory.view()["noise"]["chosen"], "anc");
}
