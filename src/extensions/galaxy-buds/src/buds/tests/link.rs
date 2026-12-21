use std::time::Duration;

use mars_ext_accessory::Retry;
use serde_json::json;
use tokio::time::Instant;

use super::*;

const RETRY_WAITS: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(6),
    Duration::from_secs(12),
];

fn failed(model: u16, now: Instant) -> Buds {
    let mut buds = connecting(model);
    let mut now = now;
    for wait in RETRY_WAITS {
        buds.link_lost(now);
        now += wait;
        buds.begin_retry_if_due(now);
    }
    buds.link_lost(now);
    buds
}

#[test]
fn a_lost_link_is_tried_again_three_times_after_growing_waits_then_has_failed() {
    let mut buds = connecting(BUDS4_PRO);
    let mut now = Instant::now();
    for wait in RETRY_WAITS {
        buds.link_lost(now);
        assert_eq!(buds.view()["link"], "connecting");
        assert!(!buds.wants_a_link());
        assert_eq!(buds.next_deadline(), Some(now + wait));
        let just_before = now + wait - Duration::from_millis(1);
        assert!(!buds.begin_retry_if_due(just_before));
        now += wait;
        assert!(buds.begin_retry_if_due(now));
        assert!(!buds.begin_retry_if_due(now));
        assert!(buds.wants_a_link());
        assert_eq!(buds.next_deadline(), None);
    }
    buds.link_lost(now);
    assert_eq!(buds.view()["link"], "failed");
    assert!(!buds.wants_a_link());
    assert_eq!(buds.next_deadline(), None);
    assert!(!buds.begin_retry_if_due(now + Duration::from_hours(1)));
}

#[test]
fn a_link_that_got_ready_and_closed_starts_its_retries_afresh() {
    let mut buds = connecting(BUDS4_PRO);
    let mut now = Instant::now();
    for wait in [RETRY_WAITS[0], RETRY_WAITS[1]] {
        buds.link_lost(now);
        now += wait;
        assert!(buds.begin_retry_if_due(now));
    }
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    buds.sent(Request::RingStart);
    assert_eq!(buds.view()["link"], "ready");
    buds.link_lost(now);
    let view = buds.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["noise"]["chosen"], Value::Null);
    assert_eq!(view["ringing"], false);
    assert_eq!(
        view["battery"],
        json!({"single": null, "left": null, "right": null, "case": null})
    );
    assert_eq!(buds.next_deadline(), Some(now + RETRY_WAITS[0]));
}

#[test]
fn a_link_made_again_shows_what_the_buds_report_not_what_was_set_before() {
    let mut buds = ready(BUDS4_PRO);
    set(&mut buds, Control::Noise, &json!("off"));
    let now = Instant::now();
    buds.link_lost(now);
    assert_eq!(buds.view()["noise"]["chosen"], Value::Null);
    assert!(buds.begin_retry_if_due(now + RETRY_WAITS[0]));
    buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
}

#[test]
fn a_link_lost_again_while_it_waits_or_has_failed_changes_nothing() {
    let now = Instant::now();
    let mut waiting = connecting(BUDS4_PRO);
    waiting.link_lost(now);
    waiting.link_lost(now + Duration::from_secs(1));
    assert_eq!(waiting.next_deadline(), Some(now + RETRY_WAITS[0]));
    let mut given_up = failed(BUDS4_PRO, now);
    given_up.link_lost(now);
    assert_eq!(given_up.view()["link"], "failed");
    assert_eq!(given_up.next_deadline(), None);
}

#[test]
fn a_socket_arriving_between_tries_is_kept_and_costs_no_retry() {
    let mut buds = connecting(BUDS4_PRO);
    let mut now = Instant::now();
    buds.link_lost(now);
    now += RETRY_WAITS[0];
    assert!(buds.begin_retry_if_due(now));
    buds.link_lost(now);
    assert!(!buds.wants_a_link());
    assert!(buds.keep_arriving_socket());
    assert!(buds.wants_a_link());
    assert_eq!(buds.view()["link"], "connecting");
    assert_eq!(buds.next_deadline(), None);
    assert!(!buds.begin_retry_if_due(now + RETRY_WAITS[1]));
    buds.link_lost(now);
    assert_eq!(buds.next_deadline(), Some(now + RETRY_WAITS[1]));
}

#[test]
fn a_socket_arriving_is_kept_while_a_link_is_tried_or_ready_and_dropped_otherwise() {
    let mut trying = connecting(BUDS4_PRO);
    assert!(trying.keep_arriving_socket());
    let mut linked = ready(BUDS4_PRO);
    assert!(linked.keep_arriving_socket());
    assert_eq!(linked.view()["link"], "ready");
    let mut given_up = failed(BUDS4_PRO, Instant::now());
    assert!(!given_up.keep_arriving_socket());
    assert_eq!(given_up.view()["link"], "failed");
    let model = Model::known(Some(BUDS_PRO), "");
    let mut unsupported = Buds::connecting(model);
    unsupported.identified(model);
    assert!(!unsupported.keep_arriving_socket());
    assert_eq!(unsupported.view()["link"], "unsupported");
}

fn disconnected(now: Instant) -> [Buds; 3] {
    let mut waiting = connecting(BUDS4_PRO);
    waiting.link_lost(now);
    let mut all = [connecting(BUDS4_PRO), ready(BUDS4_PRO), waiting];
    for buds in &mut all {
        buds.disconnected();
    }
    all
}

#[test]
fn a_link_bluez_asked_to_disconnect_waits_for_no_retry_and_shows_as_failed() {
    let now = Instant::now();
    for mut buds in disconnected(now) {
        let view = buds.view();
        assert_eq!(view["link"], "failed");
        assert_eq!(view["noise"]["chosen"], Value::Null);
        assert_eq!(buds.next_deadline(), None);
        assert!(!buds.wants_a_link());
        assert!(!buds.begin_retry_if_due(now + Duration::from_hours(1)));
        buds.link_lost(now);
        assert_eq!(buds.next_deadline(), None);
        assert_eq!(buds.ring_request(true), Err(Refused::NotReady));
        assert_eq!(buds.retry(), Ok(Retry::Begun));
        assert_eq!(buds.view()["link"], "connecting");
        assert!(buds.wants_a_link());
    }
}

#[test]
fn a_link_bluez_asked_to_disconnect_still_takes_a_socket() {
    let now = Instant::now();
    for mut buds in disconnected(now) {
        assert!(buds.keep_arriving_socket());
        assert!(buds.wants_a_link());
        buds.link_lost(now);
        assert_eq!(buds.next_deadline(), Some(now + RETRY_WAITS[0]));
    }
}

#[test]
fn a_disconnect_bluez_asks_for_changes_nothing_once_the_link_failed_or_is_unsupported() {
    let mut given_up = failed(BUDS4_PRO, Instant::now());
    given_up.disconnected();
    assert_eq!(given_up.view()["link"], "failed");
    assert_eq!(given_up.retry(), Ok(Retry::Begun));
    let model = Model::known(Some(BUDS_PRO), "");
    let mut unsupported = Buds::connecting(model);
    unsupported.identified(model);
    unsupported.disconnected();
    assert_eq!(unsupported.view()["link"], "unsupported");
}

#[test]
fn retry_from_failed_begins_a_fresh_run_of_tries() {
    let now = Instant::now();
    let mut buds = failed(BUDS4_PRO, now);
    assert_eq!(buds.view()["link"], "failed");
    assert_eq!(buds.retry(), Ok(Retry::Begun));
    assert_eq!(buds.view()["link"], "connecting");
    assert!(buds.wants_a_link());
    assert_eq!(buds.retry(), Ok(Retry::NotNeeded));
    buds.link_lost(now);
    assert_eq!(buds.next_deadline(), Some(now + RETRY_WAITS[0]));
    assert_eq!(buds.retry(), Ok(Retry::NotNeeded));
    assert_eq!(buds.next_deadline(), Some(now + RETRY_WAITS[0]));
    assert_eq!(ready(BUDS4_PRO).retry(), Ok(Retry::NotNeeded));
}
