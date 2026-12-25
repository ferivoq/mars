use serde_json::json;

use super::*;

const PHONE: &str = "one";

fn sims() -> Value {
    json!({
        "sims": [{"id": "1", "label": "Carrier A"}, {"id": "2", "label": "Carrier B\n"}],
        "default": "2",
    })
}

fn placing() -> Placing {
    let mut card = DeviceCall::placing("place:1".to_owned(), "", "5550100", 3);
    card.sim = "Carrier B".to_owned();
    card.sim_id = "2".to_owned();
    Placing {
        device: PHONE.to_owned(),
        device_name: "Pixel".to_owned(),
        place_key: "place:1".to_owned(),
        key: "place:1".to_owned(),
        card,
        reached: false,
        cancelled: false,
        join_by: Instant::now() + JOIN_LIMIT,
    }
}

fn told(state: &str, placed: Option<&str>) -> DeviceCall {
    let mut body = json!({"key": "0|com.example.dialer|7", "state": state, "name": "Alice", "number": "+15550100"});
    if let Some(placed) = placed {
        body["placed"] = json!(placed);
    }
    DeviceCall::read(&body, 4).unwrap()
}

#[test]
fn a_number_is_dialable_once_its_separators_are_gone() {
    assert_eq!(dialable(" +1 (555) 010-0 ").as_deref(), Some("+15550100"));
    assert_eq!(dialable("*123#,4").as_deref(), Some("*123#,4"));
    assert_eq!(dialable("5550100;42").as_deref(), Some("5550100;42"));
    assert_eq!(dialable(""), None);
    assert_eq!(dialable("+#*"), None);
    assert_eq!(dialable("555 Alice"), None);
    assert_eq!(dialable(&"5".repeat(81)), None);
    assert!(dialable(&"5".repeat(80)).is_some());
    assert_eq!(
        dialable("+15550100,,42#").as_deref(),
        Some("+15550100,,42#")
    );
    assert_eq!(dialable("555+0100"), None);
    assert_eq!(dialable("++5550100"), None);
    assert_eq!(dialable(",42"), None);
}

#[test]
fn sims_read_and_the_default_is_chosen_unless_one_is_asked_for() {
    let read = Sims::read(&sims(), 1).unwrap();
    assert_eq!(read.listed.len(), 2);
    assert_eq!(read.listed[1].label, "Carrier B");
    assert_eq!(read.chosen("").unwrap().id, "2");
    assert_eq!(read.chosen("1").unwrap().id, "1");
    assert!(read.chosen("9").is_none());
    let asks = Sims::read(
        &json!({"sims": [{"id": "1"}, {"id": "2"}], "default": "7"}),
        1,
    );
    let asks = asks.unwrap();
    assert!(asks.default.is_none());
    assert_eq!(asks.chosen("").unwrap().id, "1");
    assert!(Sims::read(&json!({"sims": 5}), 1).is_none());
}

#[test]
fn the_phone_dialed_from_is_the_last_linked_one_that_has_sims() {
    let mut dialer = Dialer::default();
    assert!(dialer.phone(None).is_none());
    assert!(dialer.told_sims(PHONE, &sims()));
    assert!(dialer.told_sims("two", &json!({"sims": []})));
    assert_eq!(dialer.phone(None).unwrap().0, PHONE);
    assert!(dialer.told_sims("three", &sims()));
    assert_eq!(dialer.phone(None).unwrap().0, "three");
    assert_eq!(dialer.phone(Some(PHONE)).unwrap().0, PHONE);
    assert_eq!(dialer.phone(Some("two")).unwrap().0, "three");
    assert_eq!(dialer.sims_by_device().len(), 3);
    dialer.keep_linked(&HashSet::from([PHONE.to_owned(), "two".to_owned()]));
    assert_eq!(dialer.phone(None).unwrap().0, PHONE);
    dialer.forget(PHONE);
    assert!(dialer.phone(None).is_none());
}

#[test]
fn a_phone_that_needs_a_permission_says_so_and_has_no_sims() {
    let mut dialer = Dialer::default();
    assert!(dialer.wanting().is_none());
    assert!(dialer.told_sims(PHONE, &json!({"sims": [], "needs": "phone_calls"})));
    assert!(dialer.phone(None).is_none());
    assert_eq!(dialer.wanting(), Some((PHONE, "phone_calls")));
    assert_eq!(dialer.sims_by_device()[PHONE].needs(), Some("phone_calls"));
    assert_eq!(
        needs_words(Some("phone_calls"), "Pixel"),
        "Allow Mars Link on Pixel to make, answer and end calls from this laptop"
    );
    assert_eq!(needs_words(None, "Pixel"), words::NO_PHONE);
    assert!(dialer.told_sims(PHONE, &sims()));
    assert!(dialer.wanting().is_none());
    let odd = Sims::read(&json!({"sims": [], "needs": "everything"}), 1).unwrap();
    assert_eq!(odd.needs(), None);
}

#[test]
fn a_placeholder_no_call_joined_is_due_to_end() {
    let mut dialer = Dialer {
        placing: Some(placing()),
        ..Dialer::default()
    };
    let due = dialer.join_due().unwrap().join_by;
    assert!(due > Instant::now() + JOIN_LIMIT - Duration::from_secs(5));
    let mut held = Held::default();
    let mut call = told("calling", Some("place:1"));
    let placing = dialer.placing.as_mut().unwrap();
    placing.follow(&mut held, &mut call);
    assert!(dialer.join_due().is_none());
}

#[test]
fn the_placeholder_joins_the_notification_that_names_its_place() {
    let mut held = Held::default();
    let mut placing = placing();
    held.heard(PHONE, "Pixel", placing.card.clone());
    held.keep_only(PHONE, &HashSet::new());
    assert!(held.has_key(PHONE, "place:1"));
    let mut other = told("calling", None);
    other.key = "0|com.example.dialer|8".to_owned();
    assert!(placing.follow(&mut held, &mut other).is_none());
    assert!(other.sim.is_empty());
    let mut call = told("calling", Some("place:1"));
    assert_eq!(
        placing.follow(&mut held, &mut call).as_deref(),
        Some("place:1")
    );
    assert!(!held.has_key(PHONE, "place:1"));
    assert_eq!(placing.key, "0|com.example.dialer|7");
    assert_eq!(call.sim, "Carrier B");
    assert_eq!(call.sim_id, "2");
    assert_eq!(placing.card.name, "Alice");
    assert!(!placing.reached);
    let mut later = told("active", None);
    assert!(placing.follow(&mut held, &mut later).is_none());
    assert_eq!(later.sim_id, "2");
    assert!(placing.reached);
}

#[test]
fn a_placed_call_the_line_connected_stays_so_when_the_phones_call_joins() {
    let mut held = Held::default();
    let mut placing = placing();
    held.heard(PHONE, "Pixel", placing.card.clone());
    held.call_mut(PHONE, "place:1").unwrap().connected(20);
    let mut call = told("calling", Some("place:1"));
    placing.follow(&mut held, &mut call);
    assert_eq!((call.phase, call.since_s), (Phase::Active, 20));
    assert!(placing.reached);
}

#[test]
fn an_ended_place_shows_until_closed_or_its_time_is_up_and_never_over_a_call() {
    let mut dialer = Dialer::default();
    let placing = placing();
    dialer.show_ended(&placing, Ending::Unreached);
    let shown = dialer.with_ended(View::default());
    let dict = shown.dict();
    assert_eq!(
        String::try_from(dict["note"].try_clone().unwrap()).unwrap(),
        "Couldn't reach Pixel"
    );
    assert_eq!(shown.account, "Pixel");
    let busy = View {
        call: Some(told("ringing", None)),
        ..View::default()
    };
    assert_eq!(dialer.with_ended(busy).call.unwrap().phase, Phase::Ringing);
    let until = dialer.due().unwrap();
    dialer.expire(until - Duration::from_secs(1));
    assert!(dialer.due().is_some());
    dialer.expire(until);
    assert!(dialer.due().is_none());
    dialer.show_ended(&placing, Ending::NoAnswer);
    dialer.close();
    assert_eq!(dialer.with_ended(View::default()), View::default());
}

#[test]
fn each_ending_has_its_words() {
    assert_eq!(Ending::of_placed(Some("choose_sim")), Ending::ChooseSim);
    assert_eq!(Ending::of_placed(Some("phone_calls")), Ending::PhoneCalls);
    assert_eq!(Ending::of_placed(Some("unsupported")), Ending::CantPlace);
    assert_eq!(Ending::of_placed(Some("calls_off")), Ending::CallsOff);
    assert_eq!(Ending::of_placed(None), Ending::NotPlaced);
    assert_eq!(Ending::Unjoined.words("Pixel"), "Couldn't place the call");
    assert_eq!(Ending::NoAnswer.words("Pixel"), "No answer");
    assert_eq!(
        Ending::ChooseSim.words("Pixel"),
        "Choose a SIM on your phone"
    );
    assert_eq!(Ending::Unreached.words("Pixel"), "Couldn't reach Pixel");
}

#[test]
fn only_the_call_being_placed_is_marked_cancelled() {
    let mut dialer = Dialer {
        placing: Some(placing()),
        ..Dialer::default()
    };
    dialer.cancelling("two", "place:1");
    dialer.cancelling(PHONE, "place:2");
    assert!(!dialer.placing.as_ref().unwrap().cancelled);
    assert!(dialer.is_unreached(PHONE, "place:1"));
    dialer.placing.as_mut().unwrap().reached = true;
    assert!(!dialer.is_unreached(PHONE, "place:1"));
    dialer.cancelling(PHONE, "place:1");
    assert!(dialer.placing.as_ref().unwrap().cancelled);
}

#[test]
fn a_failed_take_of_a_placed_call_says_where_its_sound_is() {
    assert_eq!(sound_note(Failure::Gone), None);
    assert_eq!(sound_note(Failure::OnPhone), Some(words::SOUND_STAYED_NOTE));
    assert_eq!(sound_note(Failure::Unreachable), Some(words::NO_LINK_NOTE));
}

#[test]
fn a_joined_call_keeps_what_was_dialed_until_the_phone_names_it() {
    let mut placing = placing();
    placing.card = DeviceCall::placing("place:1".to_owned(), "Bob", "5550101", 3);
    let mut held = Held::default();
    let bare = json!({"key": "0|com.example.dialer|7", "state": "calling", "placed": "place:1"});
    let mut call = DeviceCall::read(&bare, 4).unwrap();
    placing.follow(&mut held, &mut call);
    assert_eq!(
        (call.name.as_str(), call.number.as_str()),
        ("Bob", "5550101")
    );
    let mut named = told("calling", Some("place:1"));
    placing.follow(&mut held, &mut named);
    assert_eq!(
        (named.name.as_str(), named.number.as_str()),
        ("Alice", "+15550100")
    );
    let mut hidden = DeviceCall::read(&bare, 5).unwrap();
    placing.follow(&mut held, &mut hidden);
    assert_eq!(
        (hidden.name.as_str(), hidden.number.as_str()),
        ("Alice", "+15550100")
    );
}
