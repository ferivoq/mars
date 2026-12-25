use std::time::Duration;

use tokio::time;

use super::*;
use crate::captures::LID_CLOSED;
use crate::captures::LONG_TAP_SET_ACCEPTED;
use crate::captures::LOW_LATENCY_ON;
use crate::captures::LOW_LATENCY_SET_ACCEPTED;

const ANSWER_WITHIN: Duration = Duration::from_secs(3);
const QUIET_TIME: Duration = Duration::from_secs(2);
const LOW_LATENCY_SETTLES_IN: Duration = Duration::from_secs(1);
const LAST_RETRY_AFTER: Duration = Duration::from_secs(12);
const RETRIES_AT_MOST: usize = 3;
const A_MOMENT: Duration = Duration::from_millis(1);
const LONG_TAP_LEFT: Control = Control::Gesture(Gesture::LongTap, Side::Left);
const LONG_TAP_RIGHT: Control = Control::Gesture(Gesture::LongTap, Side::Right);
const LONG_TAP_READ: Read = Read::Gesture(Gesture::LongTap);
const NOT_DONE: &[u8] = &[0x00, 0x01, 0x86, 0xa1];

fn ask_one(buds: &mut Earbuds, read: Read) {
    assert_eq!(buds.to_ask(), [Request::Read(read)]);
    buds.sent(Request::Read(read));
}

async fn pass(buds: &mut Earbuds, time: Duration) {
    time::advance(time).await;
    let now = Instant::now();
    if buds.wake_at().is_some_and(|at| at <= now) {
        buds.woke(now);
    }
}

fn freelace_pro_with_its_services_read() -> Earbuds {
    let mut buds = Earbuds::of_product(FREELACE_PRO);
    buds.services_read(&[SERIAL_PORT_SERVICE.to_string()]);
    buds.followed(Instant::now());
    buds
}

#[test]
fn reads_go_one_at_a_time_in_order_each_after_the_last_answer() {
    let mut buds = Earbuds::of_product(FREEBUDS_5I);
    for read in Features::of_product(FREEBUDS_5I).reads() {
        ask_one(&mut buds, read);
        assert!(buds.to_ask().is_empty(), "{read:?}");
        hear(&mut buds, &answer_to(read));
    }
    assert!(buds.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_read_is_passed_over_3_seconds_later_with_nothing_heard() {
    let mut buds = ready(SE_4_ANC);
    buds.services_read(&[SERIAL_PORT_SERVICE.to_string()]);
    assert_eq!(buds.wake_at(), None);
    ask_one(&mut buds, Read::Battery);
    assert_eq!(buds.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
    pass(&mut buds, ANSWER_WITHIN.saturating_sub(A_MOMENT)).await;
    assert!(buds.to_ask().is_empty());
    pass(&mut buds, A_MOMENT).await;
    assert_eq!(buds.view()["link"], "ready");
    assert_eq!(buds.wake_at(), None);
    ask_one(&mut buds, Read::About);
    assert_eq!(buds.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
}

#[tokio::test(start_paused = true)]
async fn a_frame_that_is_no_answer_leaves_the_wait_as_it_was() {
    let mut buds = ready(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    let answer_due = buds.wake_at();
    pass(&mut buds, ANSWER_WITHIN.saturating_sub(A_MOMENT)).await;
    hear(&mut buds, LID_CLOSED);
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), answer_due);
}

#[tokio::test(start_paused = true)]
async fn an_answer_ends_the_wait_and_the_next_read_goes_at_once() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    hear(&mut buds, BATTERY_SE_4);
    assert_eq!(buds.wake_at(), None);
    ask_one(&mut buds, Read::About);
}

#[tokio::test(start_paused = true)]
async fn a_read_passed_over_is_not_asked_again_and_its_late_answer_still_counts() {
    let mut buds = ready(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    hear(&mut buds, BATTERY_SE_4);
    ask_one(&mut buds, Read::About);
    pass(&mut buds, ANSWER_WITHIN).await;
    ask_one(&mut buds, Read::Noise);
    hear(&mut buds, &answer_to(Read::About));
    assert_eq!(buds.view()["about"][0]["value"], "1.0.1.129");
    assert!(buds.to_ask().is_empty());
    hear(&mut buds, NOISE_ANC_DYNAMIC);
    ask_one(&mut buds, Read::LowLatency);
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_never_answer_the_battery_read_lose_the_link_and_fail_after_the_retries() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    for retry in 0..RETRIES_AT_MOST {
        ask_one(&mut buds, Read::Battery);
        hear(&mut buds, &answer_to(Read::About));
        pass(&mut buds, ANSWER_WITHIN).await;
        assert_eq!(buds.view()["link"], "connecting", "retry {retry}");
        assert!(!buds.wants_a_link(), "retry {retry}");
        assert_eq!(buds.wake_at(), None);
        assert_eq!(buds.view()["about"], json!([]));
        time::advance(LAST_RETRY_AFTER).await;
        assert!(buds.begin_retry_if_due(Instant::now()));
    }
    ask_one(&mut buds, Read::Battery);
    pass(&mut buds, ANSWER_WITHIN).await;
    assert_eq!(buds.view()["link"], "failed");
    assert_eq!(buds.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_battery_answer_with_no_figures_counts_as_no_answer_and_the_link_is_given_up() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    let answer_due = buds.wake_at();
    hear_tlvs(&mut buds, ids::BATTERY_READ, &[(0x7f, NOT_DONE)]);
    assert_eq!(buds.view()["link"], "connecting");
    assert!(buds.wants_a_link());
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), answer_due);
    pass(&mut buds, ANSWER_WITHIN).await;
    assert_eq!(buds.view()["link"], "connecting");
    assert!(!buds.wants_a_link());
    assert_eq!(buds.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_battery_answer_with_no_figures_after_a_battery_push_is_passed_over() {
    let mut buds = ready(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    hear_tlvs(&mut buds, ids::BATTERY_READ, &[(0x7f, NOT_DONE)]);
    assert!(buds.to_ask().is_empty());
    pass(&mut buds, ANSWER_WITHIN).await;
    assert_eq!(buds.view()["link"], "ready");
    assert_eq!(buds.view()["battery"]["case"], 84);
    ask_one(&mut buds, Read::About);
}

#[tokio::test(start_paused = true)]
async fn a_set_the_earbuds_never_answer_is_read_back_3_seconds_later_and_ends_on_the_report() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, LONG_TAP_LEFT, &json!("assistant"));
    assert_eq!(chosen(&buds, "long_tap", 0), "assistant");
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), Some(Instant::now() + ANSWER_WITHIN));
    pass(&mut buds, ANSWER_WITHIN.saturating_sub(A_MOMENT)).await;
    assert!(buds.to_ask().is_empty());
    pass(&mut buds, A_MOMENT).await;
    ask_one(&mut buds, LONG_TAP_READ);
    hear(&mut buds, LONG_TAP_SE_4);
    assert_eq!(chosen(&buds, "long_tap", 0), "noise");
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
    hear_tlvs(&mut buds, ids::LONG_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(buds.view()["refused"], Value::Null);
    assert_eq!(chosen(&buds, "long_tap", 0), "noise");
    assert!(buds.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_set_whose_read_back_is_not_answered_either_keeps_the_value_asked_and_waits_no_more() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, LONG_TAP_LEFT, &json!("assistant"));
    pass(&mut buds, ANSWER_WITHIN).await;
    ask_one(&mut buds, LONG_TAP_READ);
    pass(&mut buds, ANSWER_WITHIN).await;
    assert_eq!(chosen(&buds, "long_tap", 0), "assistant");
    assert_eq!(buds.wake_at(), None);
    set(&mut buds, LONG_TAP_RIGHT, &json!("volume_up"));
    hear_tlvs(&mut buds, ids::LONG_TAP_WRITE, &[(3, &[2])]);
    assert_eq!(chosen(&buds, "long_tap", 0), "assistant");
    assert_eq!(chosen(&buds, "long_tap", 1), "noise");
    let refused = json!({"control": "long_tap_right"});
    assert_eq!(buds.view()["refused"], refused);
}

#[tokio::test(start_paused = true)]
async fn an_answered_set_is_not_read_back_a_second_time_when_its_3_seconds_end() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, LONG_TAP_LEFT, &json!("assistant"));
    hear(&mut buds, LONG_TAP_SET_ACCEPTED);
    assert_eq!(buds.wake_at(), None);
    ask_one(&mut buds, LONG_TAP_READ);
    hear(&mut buds, LONG_TAP_SE_4);
    assert_eq!(buds.wake_at(), None);
    time::advance(ANSWER_WITHIN).await;
    assert!(buds.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_read_sent_before_a_set_does_not_end_the_wait_for_that_set() {
    let mut buds = answered_all(SE_4_ANC);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(1, &[1])]);
    ask_one(&mut buds, Read::Noise);
    set(&mut buds, Control::Noise, &json!("off"));
    hear(&mut buds, NOISE_ANC_DYNAMIC);
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[3])]);
    assert_eq!(buds.view()["refused"]["control"], "noise");
    assert_eq!(buds.view()["noise"]["chosen"], "anc");
    ask_one(&mut buds, Read::Noise);
}

#[tokio::test(start_paused = true)]
async fn the_freelace_pro_is_asked_nothing_until_2_seconds_after_its_socket_is_followed() {
    let mut buds = Earbuds::of_product(FREELACE_PRO);
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
    buds.services_read(&[SERIAL_PORT_SERVICE.to_string()]);
    assert_eq!(buds.wake_at(), None);
    buds.followed(Instant::now());
    assert_eq!(buds.view()["link"], "connecting");
    assert_eq!(buds.wake_at(), Some(Instant::now() + QUIET_TIME));
    pass(&mut buds, QUIET_TIME.saturating_sub(A_MOMENT)).await;
    hear(&mut buds, BATTERY_SE_4);
    assert_eq!(buds.view()["link"], "ready");
    assert!(buds.to_ask().is_empty());
    pass(&mut buds, A_MOMENT).await;
    ask_one(&mut buds, Read::Battery);
    hear(&mut buds, BATTERY_SE_4);
    ask_one(&mut buds, Read::About);
    hear(&mut buds, &answer_to(Read::About));
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn the_quiet_time_of_the_freelace_pro_starts_again_with_every_socket_followed() {
    let mut buds = freelace_pro_with_its_services_read();
    pass(&mut buds, QUIET_TIME).await;
    ask_one(&mut buds, Read::Battery);
    buds.link_lost(Instant::now());
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
    time::advance(LAST_RETRY_AFTER).await;
    assert!(buds.begin_retry_if_due(Instant::now()));
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
    buds.followed(Instant::now());
    assert_eq!(buds.wake_at(), Some(Instant::now() + QUIET_TIME));
    pass(&mut buds, QUIET_TIME).await;
    ask_one(&mut buds, Read::Battery);
    buds.forget_the_link();
    buds.set_link(Link::Trying { retries_made: 0 });
    assert!(buds.to_ask().is_empty());
    buds.followed(Instant::now());
    assert_eq!(buds.wake_at(), Some(Instant::now() + QUIET_TIME));
}

#[test]
fn the_freelace_pro_without_the_service_wants_no_wake() {
    let mut buds = Earbuds::of_product(FREELACE_PRO);
    buds.services_read(&[]);
    assert_eq!(buds.view()["link"], "unsupported");
    assert_eq!(buds.wake_at(), None);
    assert!(buds.to_ask().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_low_latency_set_is_read_back_a_second_after_its_answer() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(
        &mut buds,
        Control::Switch(Switch::LowLatency),
        &json!(false),
    );
    hear(&mut buds, LOW_LATENCY_SET_ACCEPTED);
    assert!(buds.to_ask().is_empty());
    assert_eq!(
        buds.wake_at(),
        Some(Instant::now() + LOW_LATENCY_SETTLES_IN)
    );
    pass(&mut buds, LOW_LATENCY_SETTLES_IN.saturating_sub(A_MOMENT)).await;
    assert!(buds.to_ask().is_empty());
    pass(&mut buds, A_MOMENT).await;
    ask_one(&mut buds, Read::LowLatency);
    hear(&mut buds, LOW_LATENCY_ON);
    assert_eq!(buds.view()["switches"]["low_latency"], true);
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn asking_no_more_stops_the_reads_and_the_wakes_until_the_next_link() {
    let mut buds = ready(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    buds.ask_no_more();
    assert!(buds.to_ask().is_empty());
    assert_eq!(buds.wake_at(), None);
    buds.link_lost(Instant::now());
    assert_eq!(buds.to_ask(), [Request::Read(Read::Battery)]);
}

#[tokio::test(start_paused = true)]
async fn a_lost_link_drops_the_wait_for_an_answer() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    ask_one(&mut buds, Read::Battery);
    buds.link_lost(Instant::now());
    assert_eq!(buds.wake_at(), None);
}

#[test]
fn a_noise_mode_change_push_owes_the_noise_read() {
    let mut buds = answered_all(SE_4_ANC);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(1, &[1])]);
    ask_one(&mut buds, Read::Noise);
    hear(&mut buds, NOISE_ANC_DYNAMIC);
    assert!(buds.to_ask().is_empty());
}

#[test]
fn a_state_push_that_holds_no_noise_mode_owes_nothing() {
    let mut buds = answered_all(SE_4_ANC);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(8, &[1]), (9, &[1])]);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(1, &[3])]);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(1, &[1, 1])]);
    assert!(buds.to_ask().is_empty());
}

#[test]
fn a_model_without_noise_control_owes_nothing_after_a_mode_change_push() {
    let mut buds = answered_all(STUDIO);
    hear_tlvs(&mut buds, ids::STATE_CHANGED, &[(1, &[1])]);
    assert!(buds.to_ask().is_empty());
}
