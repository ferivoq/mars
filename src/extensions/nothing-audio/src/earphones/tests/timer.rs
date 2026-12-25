use mars_ext_accessory::Retry;
use serde_json::json;
use tokio::time::Instant;
use tokio::time::advance;

use super::*;
use crate::earphones::waits::BATTERY_ANSWERS_WITHIN;
use crate::earphones::waits::READY_WITHIN;

fn asked_first(product: &str) -> Earphones {
    let mut earphones = Earphones::of_product(product);
    send_what_is_owed(&mut earphones);
    earphones
}

fn send_what_is_owed(earphones: &mut Earphones) {
    for request in earphones.to_ask() {
        earphones.sent(request);
    }
}

#[tokio::test(start_paused = true)]
async fn a_battery_ask_left_unanswered_is_made_once_more_and_only_once() {
    let followed = Instant::now();
    let mut earphones = asked_first("");
    let due = followed + BATTERY_ANSWERS_WITHIN;
    assert_eq!(earphones.wake_at(), Some(due));
    hear(&mut earphones, captures::BUILT_DEVICE_INFO);
    assert!(earphones.to_ask().is_empty());
    advance(BATTERY_ANSWERS_WITHIN / 2).await;
    earphones.woke(Instant::now());
    assert!(earphones.to_ask().is_empty());
    assert_eq!(earphones.wake_at(), Some(due));
    advance(BATTERY_ANSWERS_WITHIN / 2).await;
    earphones.woke(Instant::now());
    let again = Request::Ask(Query::Battery);
    assert_eq!(owed(&earphones), [again]);
    send_what_is_owed(&mut earphones);
    assert!(earphones.to_ask().is_empty());
    assert_eq!(earphones.wake_at(), Some(followed + READY_WITHIN));
    hear(&mut earphones, captures::EAR3_BATTERY_PUSH);
    assert_eq!(earphones.link(), Link::Ready);
    assert_eq!(earphones.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_battery_answer_in_time_ends_every_wait() {
    let mut earphones = asked_first("nothing-ear");
    hear(&mut earphones, captures::EAR3_BATTERY_BUDS);
    assert_eq!(earphones.wake_at(), None);
    send_what_is_owed(&mut earphones);
    assert_eq!(earphones.wake_at(), None);
    advance(READY_WITHIN).await;
    earphones.woke(Instant::now());
    assert_eq!(earphones.link(), Link::Ready);
    assert_eq!(earphones.view()["battery"]["left"], 60);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_reports_no_battery_in_time_ends_as_failed_whatever_else_it_says() {
    for talks in [false, true] {
        let mut earphones = asked_first("nothing-ear-1");
        if talks {
            hear(&mut earphones, captures::BUILT_DEVICE_INFO);
            hear(&mut earphones, captures::LATENCY_OFF);
            send_what_is_owed(&mut earphones);
        }
        advance(BATTERY_ANSWERS_WITHIN).await;
        earphones.woke(Instant::now());
        send_what_is_owed(&mut earphones);
        assert_eq!(earphones.view()["link"], "connecting", "{talks}");
        advance(READY_WITHIN.saturating_sub(BATTERY_ANSWERS_WITHIN)).await;
        earphones.woke(Instant::now());
        assert_eq!(earphones.link(), Link::Failed, "{talks}");
        let entry = earphones.view();
        assert_eq!(entry["link"], "failed");
        assert_eq!(entry["switches"], json!({}));
        assert_eq!(earphones.wake_at(), None);
        assert!(earphones.to_ask().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn a_link_given_up_is_ready_on_a_late_battery_report_and_can_be_tried_again() {
    let mut late = asked_first("nothing-ear-2");
    advance(READY_WITHIN).await;
    late.woke(Instant::now());
    assert_eq!(late.link(), Link::Failed);
    hear(&mut late, captures::EAR3_BATTERY_ALL);
    assert_eq!(late.link(), Link::Ready);
    assert_eq!(late.wake_at(), None);
    let mut again = asked_first("nothing-ear-2");
    advance(READY_WITHIN).await;
    again.woke(Instant::now());
    assert_eq!(again.retry(), Ok(Retry::Begun));
    let tried_again = Instant::now();
    let first = [Query::DeviceInfo, Query::Battery].map(Request::Ask);
    assert_eq!(owed(&again), first);
    send_what_is_owed(&mut again);
    assert_eq!(again.wake_at(), Some(tried_again + BATTERY_ANSWERS_WITHIN));
}

#[tokio::test(start_paused = true)]
async fn a_device_found_unsupported_after_the_first_asks_stays_unsupported() {
    let mut earphones = asked_first("nothing-ear");
    earphones.services_read(&["0000110b-0000-1000-8000-00805f9b34fb".to_string()]);
    assert!(earphones.to_ask().is_empty());
    advance(READY_WITHIN).await;
    earphones.woke(Instant::now());
    assert_eq!(earphones.link(), Link::Unsupported);
    assert_eq!(earphones.wake_at(), None);
    assert!(earphones.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_first_write_that_took_nothing_is_still_given_up_in_time() {
    let mut earphones = Earphones::of_product("nothing-ear");
    earphones.ask_no_more();
    assert_eq!(earphones.wake_at(), Some(Instant::now() + READY_WITHIN));
    advance(READY_WITHIN).await;
    earphones.woke(Instant::now());
    assert_eq!(earphones.link(), Link::Failed);
}

#[tokio::test(start_paused = true)]
async fn a_new_link_starts_its_waits_afresh() {
    let mut earphones = asked_first("nothing-ear");
    advance(BATTERY_ANSWERS_WITHIN).await;
    earphones.woke(Instant::now());
    send_what_is_owed(&mut earphones);
    earphones.forget_the_link();
    earphones.set_link(Link::Trying { retries_made: 0 });
    assert_eq!(earphones.wake_at(), None);
    advance(READY_WITHIN).await;
    let followed = Instant::now();
    send_what_is_owed(&mut earphones);
    assert_eq!(earphones.wake_at(), Some(followed + BATTERY_ANSWERS_WITHIN));
    earphones.woke(followed + BATTERY_ANSWERS_WITHIN);
    assert_eq!(owed(&earphones), [Request::Ask(Query::Battery)]);
    assert_eq!(earphones.wake_at(), Some(followed + READY_WITHIN));
}
