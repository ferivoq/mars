use super::*;

fn accepted_on_the_xm3() -> Vec<(&'static str, Value)> {
    vec![
        ("noise", json!("off")),
        ("noise", json!("anc")),
        ("noise", json!("wind")),
        ("noise", json!("ambient")),
        ("ambient_level", json!(0)),
        ("ambient_level", json!(20)),
        ("focus_on_voice", json!(true)),
        ("eq", json!("bass_boost")),
        ("upscaling", json!(false)),
        ("auto_power_off", json!("never")),
        ("auto_power_off", json!("180_min")),
        ("touch_controls", json!(false)),
        ("voice_guidance", json!(false)),
    ]
}

fn accepted_on_the_xm5() -> Vec<(&'static str, Value)> {
    let mut accepted = vec![
        ("noise", json!("off")),
        ("noise", json!("anc")),
        ("noise", json!("ambient")),
        ("ambient_level", json!(5)),
        ("focus_on_voice", json!(true)),
        ("eq", json!("manual")),
        ("upscaling", json!(false)),
        ("auto_power_off", json!("never")),
        ("auto_power_off", json!("taken_off")),
        ("capture_voice", json!(true)),
        ("voice_guidance", json!(false)),
        ("voice_guidance_volume", json!(0)),
        ("voice_guidance_volume", json!(4)),
        ("speak_to_chat", json!(true)),
        ("speak_to_chat_sensitivity", json!("high")),
        ("speak_to_chat_timeout", json!("never")),
        ("pause_when_taken_off", json!(false)),
    ];
    for band in ["eq_band_1", "eq_band_2", "eq_band_6"] {
        accepted.extend([(band, json!(0)), (band, json!(20))]);
    }
    accepted
}

#[test]
fn every_request_a_ready_headphone_can_make_is_framed_and_sendable() {
    for (mut headphones, accepted) in [
        (ready_xm3(), accepted_on_the_xm3()),
        (ready_xm5(), accepted_on_the_xm5()),
    ] {
        for (word, value) in accepted {
            let request = set(&mut headphones, word, &value).expect(word);
            let bytes = Headphones::framed(request).expect(word);
            assert!(!Headphones::never_sent(&bytes), "{word} {value}");
        }
    }
}

fn one(payload: &[u8]) -> (Table, Vec<u8>) {
    (Table::One, payload.to_vec())
}

fn two(payload: &[u8]) -> (Table, Vec<u8>) {
    (Table::Two, payload.to_vec())
}

#[test]
fn a_v2_set_writes_what_was_asked_and_keeps_the_rest_as_held() {
    let mut xm5 = ready_xm5();
    let written = [
        (
            "noise",
            json!("ambient"),
            one(&[0x68, 0x17, 1, 1, 1, 0, 20]),
        ),
        ("ambient_level", json!(3), one(&[0x68, 0x17, 1, 0, 1, 0, 3])),
        (
            "eq_band_2",
            json!(0),
            one(&[0x58, 0x00, 0xa0, 6, 0x14, 0, 0x0a, 0x0d, 0x09, 0x0c]),
        ),
        ("capture_voice", json!(true), one(&[0xd8, 0xd1, 0x00, 0x00])),
        (
            "voice_guidance_volume",
            json!(0),
            two(&[0x48, 0x20, 0xfe, 0x00]),
        ),
        ("speak_to_chat", json!(true), one(&[0xf8, 0x0c, 0x00, 0x01])),
        (
            "speak_to_chat_sensitivity",
            json!("high"),
            one(&[0xfc, 0x0c, 1, 0]),
        ),
        (
            "speak_to_chat_timeout",
            json!("standard"),
            one(&[0xfc, 0x0c, 0, 1]),
        ),
        (
            "pause_when_taken_off",
            json!(false),
            one(&[0xf8, 0x01, 0x01]),
        ),
    ];
    for (word, value, expected) in written {
        let request = set(&mut xm5, word, &value).expect(word);
        assert_eq!(payload_of_set(request), expected, "{word}");
    }
}

#[test]
fn a_v1_set_writes_what_was_asked_and_keeps_the_rest_as_held() {
    let mut xm3 = ready_xm3();
    let written = [
        ("noise", json!("off"), one(&[0x68, 0x02, 0, 2, 0, 1, 0, 0])),
        (
            "touch_controls",
            json!(false),
            one(&[0xd8, 0xd2, 0x01, 0x00]),
        ),
        (
            "auto_power_off",
            json!("30_min"),
            one(&[0xf8, 0x04, 0x01, 0x01, 0x01]),
        ),
        (
            "voice_guidance",
            json!(false),
            two(&[0x48, 0x01, 0x01, 0x00]),
        ),
    ];
    for (word, value, expected) in written {
        let request = set(&mut xm3, word, &value).expect(word);
        assert_eq!(payload_of_set(request), expected, "{word}");
    }
}

#[test]
fn a_set_holds_nothing_until_the_device_reports_it() {
    let mut headphones = ready_xm3();
    let before = headphones.view();
    let request = set(&mut headphones, "noise", &json!("off")).expect("a set it takes");
    headphones.sent(request);
    assert_eq!(headphones.view(), before);
    assert_eq!(headphones.to_ask(), []);
    headphones.received(&ack(1 - headphones.wire.seq()));
    let read_back = Request::Command {
        seq: headphones.wire.seq(),
        generation: Generation::V1,
        command: Command::Ask(Query::Noise(Generation::V1)),
    };
    assert_eq!(headphones.to_ask(), [read_back]);
    headphones.sent(read_back);
    assert_eq!(headphones.view(), before);
    headphones.received(&frame_in(XM3_NOISE_OFF_FRAME));
    assert_eq!(headphones.view()["noise"]["chosen"], "off");
}

fn held_sets_written(headphones: &mut Headphones) -> Vec<(Table, Vec<u8>)> {
    let mut written = Vec::new();
    loop {
        acknowledge(headphones);
        let next = headphones.to_ask();
        let &[
            request @ Request::Command {
                command: Command::Set(_),
                ..
            },
        ] = next.as_slice()
        else {
            return written;
        };
        let bytes = Headphones::framed(request).expect("a frame that is sent");
        assert!(!Headphones::never_sent(&bytes), "{request:?}");
        headphones.sent(request);
        written.push(payload_of_set(request));
    }
}

fn busy(mut headphones: Headphones) -> Headphones {
    let written = take(&mut headphones, "upscaling", &json!(false));
    let Taken::Write(request) = written else {
        panic!("a free wire writes the set at once: {written:?}");
    };
    headphones.sent(request);
    headphones
}

#[test]
fn a_set_while_a_command_awaits_its_ack_is_held_and_written_once_it_is_acknowledged() {
    let mut headphones = busy(ready_xm3());
    let before = headphones.view();
    assert_eq!(take(&mut headphones, "noise", &json!("off")), Taken::Held);
    assert_eq!(headphones.to_ask(), []);
    assert_eq!(headphones.view(), before);
    let off = one(&[0x68, 0x02, 0, 2, 0, 1, 0, 0]);
    assert_eq!(held_sets_written(&mut headphones), [off]);
    let v1 = Generation::V1;
    let read_back = talk(&mut headphones, xm3_replies);
    assert_eq!(read_back, [Query::Upscaling(v1), Query::Noise(v1)]);
    let free = take(&mut headphones, "noise", &json!("off"));
    assert!(matches!(free, Taken::Write(_)));
}

#[test]
fn only_the_latest_held_change_of_a_control_is_written_in_the_order_first_held() {
    let mut headphones = busy(ready_xm5());
    for (word, value) in [
        ("ambient_level", json!(3)),
        ("voice_guidance_volume", json!(0)),
        ("ambient_level", json!(9)),
        ("voice_guidance_volume", json!(4)),
        ("ambient_level", json!(12)),
    ] {
        assert_eq!(take(&mut headphones, word, &value), Taken::Held, "{word}");
    }
    let written = [
        one(&[0x68, 0x17, 1, 0, 1, 0, 12]),
        two(&[0x48, 0x20, 0x02, 0x00]),
    ];
    assert_eq!(held_sets_written(&mut headphones), written);
    let v2 = Generation::V2;
    let read_back = talk(&mut headphones, xm5_replies);
    let asked = [
        Query::Upscaling(v2),
        Query::Noise(v2),
        Query::VoiceGuidanceVolume,
    ];
    assert_eq!(read_back, asked);
}

#[test]
fn a_held_change_of_several_parts_is_made_from_what_was_asked_not_from_the_old_reading() {
    let mut headphones = ready_xm5();
    let mode = take(&mut headphones, "noise", &json!("anc"));
    let Taken::Write(mode) = mode else {
        panic!("a free wire writes the set at once: {mode:?}");
    };
    assert_eq!(payload_of_set(mode), one(&[0x68, 0x17, 1, 1, 0, 0, 20]));
    headphones.sent(mode);
    for (word, value) in [
        ("ambient_level", json!(7)),
        ("focus_on_voice", json!(true)),
        ("speak_to_chat_sensitivity", json!("high")),
        ("speak_to_chat_timeout", json!("long")),
        ("eq_band_1", json!(0)),
        ("eq_band_2", json!(1)),
    ] {
        assert_eq!(take(&mut headphones, word, &value), Taken::Held, "{word}");
    }
    let written = [
        one(&[0x68, 0x17, 1, 1, 0, 1, 7]),
        one(&[0xfc, 0x0c, 1, 2]),
        one(&[0x58, 0x00, 0xa0, 6, 0, 1, 0x0a, 0x0d, 0x09, 0x0c]),
    ];
    assert_eq!(held_sets_written(&mut headphones), written);
}

#[test]
fn a_set_made_while_the_read_back_is_out_keeps_what_the_set_before_it_asked() {
    let mut headphones = ready_xm5();
    let Taken::Write(mode) = take(&mut headphones, "noise", &json!("anc")) else {
        panic!("a free wire writes the set at once");
    };
    headphones.sent(mode);
    acknowledge(&mut headphones);
    assert_eq!(write(&mut headphones).len(), 1);
    let held = take(&mut headphones, "ambient_level", &json!(7));
    assert_eq!(held, Taken::Held);
    let level = one(&[0x68, 0x17, 1, 1, 0, 0, 7]);
    assert_eq!(held_sets_written(&mut headphones), [level]);
}

#[test]
fn a_held_change_is_dropped_with_the_link_and_none_is_taken_once_the_link_gave_up() {
    let mut headphones = busy(ready_xm3());
    assert_eq!(take(&mut headphones, "noise", &json!("off")), Taken::Held);
    headphones.forget_the_link();
    headphones.set_link(Link::Trying { retries_made: 0 });
    talk(&mut headphones, xm3_replies);
    assert_eq!(headphones.view()["noise"]["chosen"], "anc");
    let free = take(&mut headphones, "noise", &json!("off"));
    assert!(matches!(free, Taken::Write(_)));
    let mut headphones = busy(ready_xm3());
    headphones.ask_no_more();
    let noise = Headphones::control("noise").expect("a control");
    let refused = Err(Refused::NotReady);
    assert_eq!(headphones.take_set(noise, &json!("off")), refused);
    assert_eq!(headphones.to_ask(), []);
}

#[test]
fn a_set_before_ready_is_refused() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    let refused = Err(Refused::NotReady);
    assert_eq!(set(&mut headphones, "noise", &json!("off")), refused);
    let noise = Headphones::control("noise").expect("a control");
    let not_taken = Err(Refused::NotReady);
    assert_eq!(headphones.take_set(noise, &json!("off")), not_taken);
}

#[test]
fn state_changes_when_the_device_notifies() {
    let mut xm3 = ready_xm3();
    assert_eq!(xm3.view()["switches"]["upscaling"], true);
    xm3.received(&data(Table::One, 0, &[0xe9, 0x02, 0x00, 0x00]));
    assert_eq!(xm3.view()["switches"]["upscaling"], false);
    xm3.received(&data(Table::One, 1, &[0x13, 0x00, 0x2a, 0x01]));
    assert_eq!(xm3.view()["battery"]["single"], 42);
    assert_eq!(xm3.view()["charging"]["single"], true);
    let mut xm5 = ready_xm5();
    xm5.received(&data(Table::One, 0, &[0x69, 0x17, 1, 1, 0, 1, 7]));
    let view = xm5.view();
    assert_eq!(view["noise"]["chosen"], "anc");
    assert_eq!(view["ambient_level"]["value"], 7);
    assert_eq!(view["switches"]["focus_on_voice"], true);
}

#[test]
fn every_control_word_names_the_control_it_came_from() {
    let bands = (0..EQ_BAND_WORDS.len()).map(Control::EqBand);
    for control in Control::PLAIN.into_iter().chain(bands) {
        assert_eq!(Headphones::control(control.word()), Some(control));
    }
    for word in [
        "eq_band_0",
        "eq_band_11",
        "eq_band",
        "ring",
        "multipoint",
        "",
    ] {
        assert_eq!(Headphones::control(word), None, "{word}");
    }
}

#[test]
fn a_value_the_control_does_not_take_is_refused() {
    let mut headphones = ready_xm5();
    let bad = [
        ("noise", json!("wind")),
        ("noise", json!(1)),
        ("ambient_level", json!(21)),
        ("ambient_level", json!(-1)),
        ("ambient_level", json!("5")),
        ("focus_on_voice", json!("on")),
        ("eq", json!("loud")),
        ("eq", json!("bass_boost")),
        ("eq_band_1", json!(21)),
        ("upscaling", json!(1)),
        ("auto_power_off", json!("30_min")),
        ("capture_voice", json!("x")),
        ("voice_guidance", json!(0)),
        ("voice_guidance_volume", json!(5)),
        ("speak_to_chat", Value::Null),
        ("speak_to_chat_sensitivity", json!("medium")),
        ("speak_to_chat_timeout", json!("forever")),
        ("pause_when_taken_off", json!("off")),
    ];
    for (word, value) in bad {
        let refused = set(&mut headphones, word, &value);
        assert!(
            matches!(refused, Err(Refused::BadValue { control, .. }) if control == word),
            "{word} {value}: {refused:?}"
        );
    }
}

#[test]
fn a_control_the_device_did_not_report_is_refused() {
    let mut xm3 = ready_xm3();
    let missing = [
        "speak_to_chat",
        "speak_to_chat_sensitivity",
        "voice_guidance_volume",
        "pause_when_taken_off",
        "eq_band_1",
    ];
    for word in missing {
        let refused = Err(Refused::NotOnThisModel(word));
        assert_eq!(set(&mut xm3, word, &json!(true)), refused, "{word}");
    }
    let refused = Err(Refused::NotReported("capture_voice"));
    assert_eq!(set(&mut xm3, "capture_voice", &json!(true)), refused);
    let mut xm5 = ready_xm5();
    let refused = Err(Refused::NotReported("touch_controls"));
    assert_eq!(set(&mut xm5, "touch_controls", &json!(true)), refused);
}

#[test]
fn there_is_nothing_to_ring() {
    let headphones = ready_xm3();
    let refused = Err(Refused::NotOnThisModel("ring"));
    assert_eq!(headphones.ring_request(true), refused);
    assert_eq!(headphones.ring_request(false), refused);
}
