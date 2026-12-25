use serde_json::json;
use tokio::time::Instant;

use super::*;

fn find(earphones: &Earphones) -> Value {
    earphones.view()["find"].clone()
}

#[test]
fn ear_1_rings_whole_and_the_two_cmf_models_ring_a_side() {
    let ear1 = ready("nothing-ear-1");
    let whole = ear1.ring_request(true).expect("a request");
    let ring = Request::Ring {
        side: None,
        on: true,
    };
    assert_eq!(whole.request, ring);
    assert_eq!(
        set(&ear1, "ring_left", &json!(true)),
        Err(Refused::NotOnThisModel("ring_left"))
    );
    let lacking = Err(Refused::NotOnThisModel("ring"));
    let right = Request::Ring {
        side: Some(Side::Right),
        on: true,
    };
    for product in ["nothing-cmf-buds-pro-2", "nothing-cmf-buds-2-plus"] {
        let sides = ready(product);
        assert_eq!(sides.ring_request(true), lacking, "{product}");
        assert_eq!(set(&sides, "ring_right", &json!(true)), Ok(right));
    }
    assert_eq!(ready("nothing-ear-a").ring_request(true), lacking);
}

#[test]
fn the_ring_state_is_asked_on_the_link_and_after_every_ring_on_a_model_that_rings() {
    let ask = Request::Ask(Query::Ring);
    for (product, rings) in [("nothing-cmf-buds-pro-2", true), ("nothing-ear-a", false)] {
        let mut fresh = Earphones::of_product(product);
        send_owed(&mut fresh);
        hear(&mut fresh, captures::EAR3_BATTERY_ALL);
        assert_eq!(owed(&fresh).contains(&ask), rings, "{product}");
    }
    let mut sides = ready("nothing-cmf-buds-pro-2");
    for on in [true, false] {
        let ring = write(&mut sides, "ring_left", &json!(on));
        assert_eq!(owed(&sides), [ask], "{on}");
        send_owed(&mut sides);
        hear_built(&mut sides, 0x7002, ring.fsn, &[]);
        assert!(sides.to_ask().is_empty(), "{on}");
    }
    let mut ear1 = ready("nothing-ear-1");
    let whole = ear1.ring_request(true).expect("a request");
    ear1.sent(whole);
    assert_eq!(owed(&ear1), [ask]);
}

#[test]
fn a_ring_written_shows_until_the_accessory_reports_and_each_report_replaces_it() {
    let mut sides = ready("nothing-cmf-buds-pro-2");
    write(&mut sides, "ring_right", &json!(true));
    let shown = |left: bool, right: bool| json!({"each": true, "left": left, "right": right});
    assert_eq!(find(&sides), shown(false, true));
    hear(&mut sides, captures::BUILT_RING_LEFT_ON);
    assert_eq!(find(&sides), shown(true, false));
    hear(&mut sides, captures::BUILT_RING_UNFIT);
    assert_eq!(find(&sides), shown(true, false));
    hear(&mut sides, captures::BUILT_RING_BOTH_OFF);
    assert_eq!(find(&sides), shown(false, false));
    hear(&mut sides, captures::BUILT_RING_SINGLE_ON);
    assert_eq!(find(&sides), shown(true, false));
    assert_eq!(sides.view()["ringing"], false);
    sides.link_lost(Instant::now());
    assert_eq!(find(&sides), shown(false, false));
}

#[test]
fn the_whole_ring_follows_the_single_position_as_the_other_client_shows_it() {
    let mut ear1 = ready("nothing-ear-1");
    hear(&mut ear1, captures::BUILT_RING_LEFT_ON);
    assert_eq!(ear1.view()["ringing"], false);
    hear(&mut ear1, captures::BUILT_RING_SINGLE_ON);
    assert_eq!(ear1.view()["ringing"], true);
    let stop = ear1.ring_request(false).expect("a request");
    ear1.sent(stop);
    assert_eq!(ear1.view()["ringing"], false);
    let mut silent = ready("nothing-ear-a");
    hear(&mut silent, captures::BUILT_RING_SINGLE_ON);
    assert_eq!(silent.view()["ringing"], false);
    assert_eq!(find(&silent), Value::Null);
}

#[test]
fn a_whole_ring_is_refused_while_a_set_awaits_its_ack() {
    let mut ear1 = ready("nothing-ear-1");
    let noise = write(&mut ear1, "noise", &json!("off"));
    assert_eq!(ear1.ring_request(true), Err(Refused::NotReady));
    hear_built(&mut ear1, 0x700f, noise.fsn, &[]);
    assert!(ear1.ring_request(true).is_ok());
}
