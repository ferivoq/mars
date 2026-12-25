use serde_json::json;

use super::*;
use crate::captures::*;
use crate::request::Command;
use crate::request::Gauge;

mod handshake;
mod link;
mod sets;
mod timer;
mod view;

const XM3: &str = "sony-wh-1000xm3";
const XM5: &str = "sony-wf-1000xm5";

type Replies = fn(Query) -> Option<Vec<u8>>;

fn frame_in(bytes: &[u8]) -> Frame {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.next().expect("a whole frame")
}

fn data(table: Table, seq: u8, payload: &[u8]) -> Frame {
    Frame {
        kind: Kind::Data(table),
        seq,
        payload: payload.to_vec(),
    }
}

fn ack(seq: u8) -> Frame {
    Frame {
        kind: Kind::Ack,
        seq,
        payload: Vec::new(),
    }
}

fn connecting(product: &str, service: &str) -> Headphones {
    let mut headphones = Headphones::of_product(product);
    headphones.services_read(&[service.to_string()]);
    headphones
}

fn talk(headphones: &mut Headphones, replies: Replies) -> Vec<Query> {
    let mut asked = Vec::new();
    let mut device_seq = 0;
    loop {
        let requests = headphones.to_ask();
        if requests.is_empty() {
            return asked;
        }
        for request in requests {
            let bytes = Headphones::framed(request).expect("a frame that is sent");
            assert!(!Headphones::never_sent(&bytes), "{request:?}");
            headphones.sent(request);
            let Request::Command {
                seq,
                command: Command::Ask(query),
                ..
            } = request
            else {
                continue;
            };
            asked.push(query);
            if let Some(payload) = replies(query) {
                let (table, _) = query.payload();
                headphones.received(&data(table, device_seq, &payload));
                device_seq = 1 - device_seq;
            }
            headphones.received(&ack(1 - seq));
        }
    }
}

fn set(headphones: &mut Headphones, word: &str, value: &Value) -> Result<Request, Refused> {
    let control = Headphones::control(word).expect("a control");
    headphones.set_request(control, value)
}

fn take(headphones: &mut Headphones, word: &str, value: &Value) -> Taken<Request> {
    let control = Headphones::control(word).expect("a control");
    headphones.take_set(control, value).expect(word)
}

fn acknowledge(headphones: &mut Headphones) {
    headphones.received(&ack(1 - headphones.wire.seq()));
}

fn write(headphones: &mut Headphones) -> Vec<Request> {
    let requests = headphones.to_ask();
    for request in &requests {
        headphones.sent(*request);
    }
    requests
}

fn payload_of_set(request: Request) -> (Table, Vec<u8>) {
    let Request::Command { command, .. } = request else {
        panic!("{request:?}");
    };
    command.payload()
}

fn xm3_replies(query: Query) -> Option<Vec<u8>> {
    let payload = |frame: &[u8]| frame_in(frame).payload;
    Some(match query {
        Query::ProtocolInfo => payload(XM3_PROTOCOL_FRAME),
        Query::ModelName => payload(XM3_MODEL_FRAME),
        Query::Firmware => payload(XM3_FIRMWARE_FRAME),
        Query::Functions(_) => payload(XM3_FUNCTIONS_FRAME),
        Query::Battery(_) => payload(XM3_BATTERY_FRAME),
        Query::Codec(_) => XM3_CODEC.to_vec(),
        Query::Noise(_) => payload(XM3_NOISE_FRAME),
        Query::EqOffer(_) => payload(XM3_EQ_OFFER_FRAME),
        Query::Eq(_) => payload(XM3_EQ_FRAME),
        Query::Upscaling(_) => XM3_UPSCALING_HELD.to_vec(),
        Query::AutoPowerOffOffer => XM3_AUTO_POWER_OFF_OFFER.to_vec(),
        Query::AutoPowerOff(_) => XM3_AUTO_POWER_OFF.to_vec(),
        Query::SwitchName(slot) if slot.wire() == 0xd1 => XM3_KEY_ASSIGNMENT_NAME.to_vec(),
        Query::SwitchName(_) => XM3_TOUCH_CONTROLS_NAME.to_vec(),
        Query::Switch(slot) if slot.wire() == 0xd1 => XM3_KEY_ASSIGNMENT.to_vec(),
        Query::Switch(_) => XM3_TOUCH_CONTROLS.to_vec(),
        Query::VoiceGuidance(_) => XM3_VOICE_GUIDANCE.to_vec(),
        Query::VoiceGuidanceVolume
        | Query::SpeakToChat
        | Query::SpeakToChatTuning
        | Query::PauseWhenTakenOff => return None,
    })
}

fn xm5_replies(query: Query) -> Option<Vec<u8>> {
    let eq_offer: &[u8] = &[0x51, 0x00, 0x06, 0x15, 0x02, 0x00, 0x00, 0xa0, 0x00];
    let payload: &[u8] = match query {
        Query::ProtocolInfo => XM5_PROTOCOL,
        Query::ModelName => XM5_MODEL,
        Query::Firmware => XM5_FIRMWARE,
        Query::Functions(Table::One) => XM5_FUNCTIONS_ONE,
        Query::Functions(Table::Two) => XM5_FUNCTIONS_TWO,
        Query::Battery(Gauge::V2 {
            cells: Cells::Case, ..
        }) => XM5_BATTERY_CASE,
        Query::Battery(_) => XM5_BATTERY_PAIR,
        Query::Codec(_) => XM5_CODEC,
        Query::Noise(_) => XM5_NOISE,
        Query::EqOffer(_) => eq_offer,
        Query::Eq(_) => XM5_EQ,
        Query::Upscaling(_) => XM5_UPSCALING,
        Query::AutoPowerOff(_) => XM5_AUTO_POWER_OFF,
        Query::SwitchName(slot) if slot.wire() == 0xd1 => XM5_CAPTURE_VOICE_NAME,
        Query::SwitchName(_) => XM5_MULTIPOINT_NAME,
        Query::Switch(slot) if slot.wire() == 0xd1 => XM5_CAPTURE_VOICE,
        Query::Switch(_) => XM5_MULTIPOINT,
        Query::VoiceGuidance(_) => XM5_VOICE_GUIDANCE,
        Query::VoiceGuidanceVolume => XM5_VOICE_GUIDANCE_VOLUME,
        Query::SpeakToChat => XM5_SPEAK_TO_CHAT,
        Query::SpeakToChatTuning => XM5_SPEAK_TO_CHAT_TUNING,
        Query::PauseWhenTakenOff => XM5_PAUSE_WHEN_TAKEN_OFF,
        Query::AutoPowerOffOffer => return None,
    };
    Some(payload.to_vec())
}

fn ready_xm3() -> Headphones {
    let mut headphones = connecting(XM3, SERVICE_V1);
    talk(&mut headphones, xm3_replies);
    headphones
}

fn ready_xm5() -> Headphones {
    let mut headphones = connecting(XM5, SERVICE_V2);
    talk(&mut headphones, xm5_replies);
    headphones
}
