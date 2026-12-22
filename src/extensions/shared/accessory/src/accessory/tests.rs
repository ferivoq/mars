use serde_json::Value;

use super::*;
use crate::test_accessory::Line;
use crate::test_accessory::Request;
use crate::test_accessory::TestAccessory;
use crate::test_accessory::UNSUPPORTED_UUID;

const RETRY_WAITS: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(6),
    Duration::from_secs(12),
];

fn connecting() -> TestAccessory {
    TestAccessory::of_product("")
}

fn ready() -> TestAccessory {
    let mut accessory = connecting();
    accessory.received(&Line::Level(5));
    accessory
}

fn unsupported() -> TestAccessory {
    let mut accessory = connecting();
    accessory.services_read(&[UNSUPPORTED_UUID.to_string()]);
    accessory
}

fn failed(now: Instant) -> TestAccessory {
    let mut accessory = connecting();
    let mut now = now;
    for wait in RETRY_WAITS {
        accessory.link_lost(now);
        now += wait;
        accessory.begin_retry_if_due(now);
    }
    accessory.link_lost(now);
    accessory
}

fn disconnected(now: Instant) -> [TestAccessory; 3] {
    let mut waiting = connecting();
    waiting.link_lost(now);
    let mut all = [connecting(), ready(), waiting];
    for accessory in &mut all {
        accessory.disconnected();
    }
    all
}

#[test]
fn a_lost_link_is_tried_again_three_times_after_growing_waits_then_has_failed() {
    let mut accessory = connecting();
    let mut now = Instant::now();
    for wait in RETRY_WAITS {
        accessory.link_lost(now);
        assert_eq!(accessory.view()["link"], "connecting");
        assert!(!accessory.wants_a_link());
        assert_eq!(accessory.next_deadline(), Some(now + wait));
        let just_before = now + wait - Duration::from_millis(1);
        assert!(!accessory.begin_retry_if_due(just_before));
        now += wait;
        assert!(accessory.begin_retry_if_due(now));
        assert!(!accessory.begin_retry_if_due(now));
        assert!(accessory.wants_a_link());
        assert_eq!(accessory.next_deadline(), None);
    }
    accessory.link_lost(now);
    assert_eq!(accessory.view()["link"], "failed");
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.next_deadline(), None);
    assert!(!accessory.begin_retry_if_due(now + Duration::from_hours(1)));
}

#[test]
fn a_link_that_got_ready_and_closed_starts_its_retries_afresh() {
    let mut accessory = connecting();
    let mut now = Instant::now();
    for wait in [RETRY_WAITS[0], RETRY_WAITS[1]] {
        accessory.link_lost(now);
        now += wait;
        assert!(accessory.begin_retry_if_due(now));
    }
    accessory.received(&Line::Level(5));
    accessory.sent(Request::RingStart);
    assert_eq!(accessory.view()["link"], "ready");
    accessory.link_lost(now);
    let view = accessory.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["level"], Value::Null);
    assert_eq!(view["ringing"], false);
    assert_eq!(accessory.next_deadline(), Some(now + RETRY_WAITS[0]));
}

#[test]
fn a_link_made_again_shows_what_the_accessory_reports_not_what_was_set_before() {
    let mut accessory = ready();
    accessory.sent(Request::SetVolume(4));
    assert_eq!(accessory.view()["volume"], 4);
    let now = Instant::now();
    accessory.link_lost(now);
    assert_eq!(accessory.view()["volume"], Value::Null);
    assert!(accessory.begin_retry_if_due(now + RETRY_WAITS[0]));
    accessory.received(&Line::Level(7));
    assert_eq!(accessory.view()["level"], 7);
    assert_eq!(accessory.view()["volume"], Value::Null);
}

#[test]
fn a_link_lost_again_while_it_waits_or_has_failed_changes_nothing() {
    let now = Instant::now();
    let mut waiting = connecting();
    waiting.link_lost(now);
    waiting.link_lost(now + Duration::from_secs(1));
    assert_eq!(waiting.next_deadline(), Some(now + RETRY_WAITS[0]));
    let mut given_up = failed(now);
    given_up.link_lost(now);
    assert_eq!(given_up.view()["link"], "failed");
    assert_eq!(given_up.next_deadline(), None);
}

#[test]
fn a_socket_arriving_between_tries_is_kept_and_costs_no_retry() {
    let mut accessory = connecting();
    let mut now = Instant::now();
    accessory.link_lost(now);
    now += RETRY_WAITS[0];
    assert!(accessory.begin_retry_if_due(now));
    accessory.link_lost(now);
    assert!(!accessory.wants_a_link());
    assert!(accessory.keep_arriving_socket());
    assert!(accessory.wants_a_link());
    assert_eq!(accessory.view()["link"], "connecting");
    assert_eq!(accessory.next_deadline(), None);
    assert!(!accessory.begin_retry_if_due(now + RETRY_WAITS[1]));
    accessory.link_lost(now);
    assert_eq!(accessory.next_deadline(), Some(now + RETRY_WAITS[1]));
}

#[test]
fn a_socket_arriving_is_kept_while_a_link_is_tried_or_ready_and_dropped_otherwise() {
    let mut trying = connecting();
    assert!(trying.keep_arriving_socket());
    let mut linked = ready();
    assert!(linked.keep_arriving_socket());
    assert_eq!(linked.view()["link"], "ready");
    let mut given_up = failed(Instant::now());
    assert!(!given_up.keep_arriving_socket());
    assert_eq!(given_up.view()["link"], "failed");
    let mut unsupported = unsupported();
    assert!(!unsupported.keep_arriving_socket());
    assert_eq!(unsupported.view()["link"], "unsupported");
}

#[test]
fn a_link_the_bluetooth_stack_asked_to_disconnect_waits_for_no_retry_and_shows_as_failed() {
    let now = Instant::now();
    for mut accessory in disconnected(now) {
        let view = accessory.view();
        assert_eq!(view["link"], "failed");
        assert_eq!(view["level"], Value::Null);
        assert_eq!(accessory.next_deadline(), None);
        assert!(!accessory.wants_a_link());
        assert!(!accessory.begin_retry_if_due(now + Duration::from_hours(1)));
        accessory.link_lost(now);
        assert_eq!(accessory.next_deadline(), None);
        assert_eq!(accessory.ring_request(true), Err(Refused::NotReady));
        assert_eq!(accessory.retry(), Ok(Retry::Begun));
        assert_eq!(accessory.view()["link"], "connecting");
        assert!(accessory.wants_a_link());
    }
}

#[test]
fn a_link_the_bluetooth_stack_asked_to_disconnect_still_takes_a_socket() {
    let now = Instant::now();
    for mut accessory in disconnected(now) {
        assert!(accessory.keep_arriving_socket());
        assert!(accessory.wants_a_link());
        accessory.link_lost(now);
        assert_eq!(accessory.next_deadline(), Some(now + RETRY_WAITS[0]));
    }
}

#[test]
fn a_disconnect_asked_for_changes_nothing_once_the_link_failed_or_is_unsupported() {
    let mut given_up = failed(Instant::now());
    given_up.disconnected();
    assert_eq!(given_up.view()["link"], "failed");
    assert_eq!(given_up.retry(), Ok(Retry::Begun));
    let mut unsupported = unsupported();
    unsupported.disconnected();
    assert_eq!(unsupported.view()["link"], "unsupported");
}

#[test]
fn retry_from_failed_begins_a_fresh_run_of_tries() {
    let now = Instant::now();
    let mut accessory = failed(now);
    assert_eq!(accessory.view()["link"], "failed");
    assert_eq!(accessory.retry(), Ok(Retry::Begun));
    assert_eq!(accessory.view()["link"], "connecting");
    assert!(accessory.wants_a_link());
    assert_eq!(accessory.retry(), Ok(Retry::NotNeeded));
    accessory.link_lost(now);
    assert_eq!(accessory.next_deadline(), Some(now + RETRY_WAITS[0]));
    assert_eq!(accessory.retry(), Ok(Retry::NotNeeded));
    assert_eq!(accessory.next_deadline(), Some(now + RETRY_WAITS[0]));
    assert_eq!(ready().retry(), Ok(Retry::NotNeeded));
}

#[test]
fn retry_on_an_unsupported_accessory_is_refused_and_links_nothing() {
    let mut unsupported = unsupported();
    assert_eq!(unsupported.retry(), Err(Refused::UnsupportedModel));
    assert!(!unsupported.wants_a_link());
    assert_eq!(unsupported.next_deadline(), None);
    unsupported.link_lost(Instant::now());
    assert_eq!(unsupported.view()["link"], "unsupported");
}

#[test]
fn losing_the_link_forgets_what_was_heard_and_asked() {
    let mut accessory = ready();
    accessory.sent(Request::Greet);
    assert!(accessory.to_ask().is_empty());
    accessory.link_lost(Instant::now());
    assert_eq!(accessory.to_ask(), [Request::Greet]);
    assert_eq!(accessory.view()["level"], Value::Null);
}

fn needing_setup() -> TestAccessory {
    let mut accessory = ready();
    accessory.needs_setup();
    accessory
}

#[test]
fn an_accessory_that_needs_setting_up_forgets_what_was_heard_and_waits_for_the_user() {
    let mut accessory = needing_setup();
    assert_eq!(Link::NeedsSetup.word(), "needs_setup");
    assert_eq!(accessory.view()["link"], "needs_setup");
    assert_eq!(accessory.view()["level"], Value::Null);
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.next_deadline(), None);
    assert!(!accessory.keep_arriving_socket());
    assert_eq!(accessory.retry(), Ok(Retry::NotNeeded));
    assert_eq!(accessory.link(), Link::NeedsSetup);
}

#[test]
fn setting_up_begins_only_for_an_accessory_that_needs_it() {
    let mut accessory = needing_setup();
    assert_eq!(accessory.begin_set_up(), Ok(Retry::Begun));
    assert_eq!(accessory.link(), Link::Trying { retries_made: 0 });
    let now = Instant::now();
    let mut waiting = connecting();
    waiting.link_lost(now);
    let mut disconnected = connecting();
    disconnected.disconnected();
    for mut other in [connecting(), waiting, ready(), disconnected, failed(now)] {
        let link = other.link();
        assert_eq!(other.begin_set_up(), Ok(Retry::NotNeeded));
        assert_eq!(other.link(), link);
    }
    let mut unsupported = unsupported();
    assert_eq!(unsupported.begin_set_up(), Err(Refused::UnsupportedModel));
    assert_eq!(unsupported.link(), Link::Unsupported);
}

#[test]
fn a_set_up_that_failed_leaves_the_link_failed() {
    let mut accessory = needing_setup();
    assert_eq!(accessory.begin_set_up(), Ok(Retry::Begun));
    accessory.set_up_failed();
    assert_eq!(accessory.link(), Link::Failed);
    assert!(!accessory.wants_a_link());
    assert_eq!(accessory.next_deadline(), None);
}
