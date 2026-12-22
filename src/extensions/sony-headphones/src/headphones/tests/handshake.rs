use mars_ext_accessory::SERIAL_PORT_SERVICE;
use tokio::time::Instant;

use super::*;
use crate::readings::Slot;

fn slot(wire: u8) -> Slot {
    Slot::from_wire(wire).expect("a general setting's slot")
}

fn command(seq: u8, query: Query) -> Request {
    Request::Command {
        seq,
        generation: Generation::V1,
        command: Command::Ask(query),
    }
}

#[test]
fn a_v1_headphone_is_asked_the_handshake_then_what_it_lists() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    let v1 = Generation::V1;
    let asked = talk(&mut headphones, xm3_replies);
    let expected = [
        Query::ProtocolInfo,
        Query::ModelName,
        Query::Firmware,
        Query::Functions(Table::One),
        Query::Battery(Gauge::V1(Cells::Single)),
        Query::Codec(v1),
        Query::Noise(v1),
        Query::EqOffer(v1),
        Query::Eq(v1),
        Query::Upscaling(v1),
        Query::AutoPowerOffOffer,
        Query::AutoPowerOff(v1),
        Query::SwitchName(slot(0xd1)),
        Query::Switch(slot(0xd1)),
        Query::SwitchName(slot(0xd2)),
        Query::Switch(slot(0xd2)),
        Query::VoiceGuidance(v1),
    ];
    assert_eq!(asked, expected);
    assert_eq!(headphones.to_ask(), []);
}

#[test]
fn a_v2_headphone_is_asked_both_tables_and_what_they_list() {
    let mut headphones = connecting(XM5, SERVICE_V2);
    let v2 = Generation::V2;
    let battery = |cells| {
        Query::Battery(Gauge::V2 {
            cells,
            with_threshold: true,
        })
    };
    let asked = talk(&mut headphones, xm5_replies);
    let expected = [
        Query::ProtocolInfo,
        Query::ModelName,
        Query::Firmware,
        Query::Functions(Table::One),
        Query::Functions(Table::Two),
        battery(Cells::Pair),
        battery(Cells::Case),
        Query::Codec(v2),
        Query::Noise(v2),
        Query::EqOffer(v2),
        Query::Eq(v2),
        Query::Upscaling(v2),
        Query::AutoPowerOff(v2),
        Query::SwitchName(slot(0xd1)),
        Query::Switch(slot(0xd1)),
        Query::SwitchName(slot(0xd2)),
        Query::Switch(slot(0xd2)),
        Query::VoiceGuidance(v2),
        Query::VoiceGuidanceVolume,
        Query::SpeakToChat,
        Query::SpeakToChatTuning,
        Query::PauseWhenTakenOff,
    ];
    assert_eq!(asked, expected);
}

#[test]
fn table_two_is_not_asked_when_the_device_says_it_is_disabled() {
    let replies: Replies = |query| match query {
        Query::ProtocolInfo => Some(vec![0x01, 0x00, 0x03, 0x00, 0x30, 0x18, 0x00, 0x01]),
        other => xm5_replies(other),
    };
    let mut headphones = connecting(XM5, SERVICE_V2);
    let asked = talk(&mut headphones, replies);
    assert!(!asked.contains(&Query::Functions(Table::Two)));
    assert!(!asked.contains(&Query::VoiceGuidanceVolume));
}

#[test]
fn one_command_waits_for_its_ack_and_every_data_frame_is_acknowledged() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    let first = command(0, Query::ProtocolInfo);
    assert_eq!(headphones.to_ask(), [first]);
    headphones.sent(first);
    assert_eq!(headphones.to_ask(), []);
    headphones.received(&frame_in(XM3_PROTOCOL_FRAME));
    let owed = Request::Acknowledge { seq: 1 };
    assert_eq!(headphones.to_ask(), [owed]);
    headphones.sent(owed);
    assert_eq!(headphones.to_ask(), []);
    headphones.received(&frame_in(XM3_ACK_OF_SEQ_ZERO_FRAME));
    assert_eq!(headphones.to_ask(), [command(1, Query::ModelName)]);
}

#[test]
fn each_data_frame_is_owed_an_ack_of_the_other_seq() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    headphones.sent(command(0, Query::ProtocolInfo));
    headphones.received(&data(Table::One, 0, &[0x53, 0x01, 0x00]));
    headphones.received(&data(Table::One, 1, &[0x53, 0x01, 0x00]));
    let owed = [
        Request::Acknowledge { seq: 1 },
        Request::Acknowledge { seq: 0 },
    ];
    assert_eq!(headphones.to_ask(), owed);
}

#[test]
fn a_stale_ack_and_an_ack_with_nothing_awaiting_change_nothing() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    headphones.received(&ack(1));
    assert_eq!(headphones.wire.seq(), 0);
    headphones.sent(command(0, Query::ProtocolInfo));
    headphones.received(&ack(0));
    assert_eq!(headphones.wire.seq(), 0);
    assert!(!headphones.wire.takes_a_command());
    headphones.received(&ack(1));
    assert_eq!(headphones.wire.seq(), 1);
    assert!(headphones.wire.takes_a_command());
    headphones.received(&ack(0));
    assert_eq!(headphones.wire.seq(), 1);
}

#[test]
fn it_is_ready_only_once_the_protocol_and_the_functions_were_heard() {
    let functions = frame_in(XM3_FUNCTIONS_FRAME);
    let mut headphones = connecting(XM3, SERVICE_V1);
    headphones.received(&functions);
    assert_eq!(headphones.view()["link"], "connecting");
    let mut headphones = connecting(XM3, SERVICE_V1);
    headphones.received(&frame_in(XM3_PROTOCOL_FRAME));
    assert_eq!(headphones.view()["link"], "connecting");
    headphones.received(&functions);
    assert_eq!(headphones.view()["link"], "ready");
}

#[test]
fn a_product_without_a_source_is_asked_only_its_battery() {
    let mut headphones = connecting("sony-wh-ch520", SERVICE_V1);
    let asked = talk(&mut headphones, xm3_replies);
    let expected = [
        Query::ProtocolInfo,
        Query::Functions(Table::One),
        Query::Battery(Gauge::V1(Cells::Single)),
    ];
    assert_eq!(asked, expected);
    let view = headphones.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["battery"]["single"], 100);
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["eq"], Value::Null);
    assert_eq!(view["switches"], json!({}));
    assert_eq!(view["about"], json!([]));
    let refused = Err(Refused::NotOnThisModel("noise"));
    assert_eq!(set(&mut headphones, "noise", &json!("off")), refused);
}

#[test]
fn a_v2_product_without_a_source_is_not_asked_table_two() {
    let mut headphones = connecting("", SERVICE_V2);
    let asked = talk(&mut headphones, xm5_replies);
    assert_eq!(asked.len(), 4);
    assert_eq!(asked[1], Query::Functions(Table::One));
    assert!(
        asked[2..]
            .iter()
            .all(|query| matches!(query, Query::Battery(_)))
    );
    assert_eq!(headphones.view()["battery"]["case"], 53);
}

#[test]
fn a_device_without_either_service_is_unsupported() {
    let mut headphones = connecting(XM3, SERIAL_PORT_SERVICE);
    assert_eq!(headphones.view()["link"], "unsupported");
    assert_eq!(headphones.to_ask(), []);
    headphones.received(&frame_in(XM3_PROTOCOL_FRAME));
    assert_eq!(headphones.to_ask(), []);
    let refused = Err(Refused::UnsupportedModel);
    assert_eq!(set(&mut headphones, "noise", &json!("off")), refused);
    assert_eq!(headphones.retry(), Err(Refused::UnsupportedModel));
}

#[test]
fn the_v2_service_wins_and_case_is_ignored() {
    let mut headphones = Headphones::of_product(XM5);
    headphones.services_read(&[SERVICE_V1.to_string(), SERVICE_V2.to_uppercase()]);
    assert_eq!(headphones.generation, Some(Generation::V2));
}

#[test]
fn a_reply_of_the_other_generation_makes_it_unsupported() {
    let mut v1 = connecting(XM3, SERVICE_V1);
    v1.received(&data(Table::One, 0, XM5_PROTOCOL));
    assert_eq!(v1.view()["link"], "unsupported");
    assert_eq!(v1.to_ask(), []);
    let mut v2 = connecting(XM5, SERVICE_V2);
    v2.received(&frame_in(XM3_PROTOCOL_FRAME));
    assert_eq!(v2.view()["link"], "unsupported");
}

#[test]
fn a_lost_link_forgets_everything_but_the_generation() {
    let mut headphones = ready_xm3();
    let now = Instant::now();
    headphones.link_lost(now);
    let view = headphones.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["battery"]["single"], Value::Null);
    assert_eq!(view["noise"], Value::Null);
    assert_eq!(view["eq"], Value::Null);
    assert_eq!(view["about"], json!([]));
    assert_eq!(headphones.generation, Some(Generation::V1));
    let deadline = headphones.next_deadline().expect("a retry");
    assert!(headphones.begin_retry_if_due(deadline));
    assert_eq!(headphones.to_ask(), [command(0, Query::ProtocolInfo)]);
}

#[test]
fn a_write_that_took_nothing_gives_up_the_questions_and_the_sets() {
    let mut headphones = ready_xm3();
    headphones.ask_no_more();
    assert_eq!(headphones.to_ask(), []);
    let refused = Err(Refused::NotReady);
    assert_eq!(set(&mut headphones, "noise", &json!("off")), refused);
}
