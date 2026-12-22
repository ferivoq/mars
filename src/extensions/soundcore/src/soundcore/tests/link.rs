use tokio::time::Instant;

use super::*;

#[test]
fn nothing_is_asked_before_the_services_are_read() {
    let accessory = Soundcore::of_product(LIFE_Q30_PRODUCT);
    assert_eq!(accessory.view()["link"], "connecting");
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn the_state_is_asked_for_once() {
    let mut accessory = connected(LIFE_Q30_PRODUCT, SERIAL_PORT_SERVICE);
    assert_eq!(accessory.to_ask(), [Request::AskState]);
    accessory.sent(Request::AskState);
    assert!(accessory.to_ask().is_empty());
}

#[test]
fn a_model_learned_after_the_socket_came_is_asked_for_its_state_then() {
    let mut accessory = Soundcore::of_product(LIFE_Q30_PRODUCT);
    assert!(accessory.keep_arriving_socket());
    assert!(accessory.to_ask().is_empty());
    assert_eq!(accessory.wake_at(), None);
    accessory.services_read(&[SERIAL_PORT_SERVICE.to_string()]);
    assert_eq!(accessory.to_ask(), [Request::AskState]);
    accessory.sent(Request::AskState);
    hear(&mut accessory, LIFE_Q30_STATE);
    assert_eq!(accessory.view()["link"], "ready");
    assert_eq!(accessory.view()["battery"]["single"], 100);
}

#[test]
fn the_state_reply_makes_the_link_ready() {
    let mut accessory = connected("", LIBERTY_4_NC_SERVICE);
    push(&mut accessory, command::BATTERY_LEVEL, &[1, 1]);
    assert_eq!(accessory.view()["link"], "connecting");
    hear(&mut accessory, LIBERTY_4_NC_STATE);
    assert_eq!(accessory.view()["link"], "ready");
}

#[test]
fn frames_heard_before_the_services_are_read_are_ignored() {
    let mut accessory = Soundcore::of_product(LIFE_Q30_PRODUCT);
    hear(&mut accessory, LIFE_Q30_STATE);
    assert_eq!(accessory.view()["link"], "connecting");
    assert_eq!(accessory.view()["noise"], Value::Null);
}

#[test]
fn a_lost_link_forgets_what_was_heard_and_asks_again() {
    let mut accessory = liberty_4_nc();
    accessory.ask_no_more();
    accessory.link_lost(Instant::now());
    let view = accessory.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["battery"]["left"], Value::Null);
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["switches"], json!({}));
    assert_eq!(view["about"], json!([]));
    assert_eq!(accessory.to_ask(), [Request::AskState]);
}

#[test]
fn a_device_without_a_supported_service_or_product_is_unsupported() {
    let cases = [
        (LIFE_Q30_PRODUCT, "0000110b-0000-1000-8000-00805f9b34fb"),
        ("anker-soundcore-other", SERIAL_PORT_SERVICE),
    ];
    for (product, service) in cases {
        let accessory = connected(product, service);
        assert_eq!(accessory.view()["link"], "unsupported");
        assert!(accessory.to_ask().is_empty());
        assert_eq!(
            set(&accessory, "noise", &json!("anc")),
            Err(Refused::UnsupportedModel)
        );
    }
}

#[test]
fn ringing_is_not_on_these_models() {
    let accessory = liberty_4_nc();
    for on in [true, false] {
        assert_eq!(
            accessory.ring_request(on),
            Err(Refused::NotOnThisModel("ring"))
        );
    }
    assert_eq!(accessory.view()["ringing"], false);
}
