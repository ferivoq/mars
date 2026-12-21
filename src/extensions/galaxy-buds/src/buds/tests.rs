use serde_json::Value;
use serde_json::json;

use super::*;
use crate::captures::BUDS4_PRO_EXTENDED_STATUS;
use crate::frame;
use crate::frame::Frames;

mod about;
mod accessory;
mod link;
mod models;
mod sets;
mod view;

const BUDS_PRO: u16 = 0x012a;
const BUDS2: u16 = 0x013c;
const BUDS2_PRO: u16 = 0x0146;
const BUDS_FE: u16 = 0x014a;
const BUDS3_PRO: u16 = 0x0154;
const BUDS4: u16 = 0x0163;
const BUDS4_PRO: u16 = 0x0167;
const EXTENDED_STATUS: u8 = 0x61;

fn frame_in(bytes: &[u8]) -> Frame {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.next().expect("a whole frame")
}

fn connecting(model: u16) -> Buds {
    Buds::connecting(Model::known(Some(model), ""))
}

fn ready_with(model: u16, extended_status: &[u8]) -> Buds {
    let mut buds = connecting(model);
    buds.received(&frame_in(extended_status));
    buds
}

fn ready(model: u16) -> Buds {
    ready_with(model, BUDS4_PRO_EXTENDED_STATUS)
}

fn extended_status_with(at: usize, byte: u8) -> Frame {
    let capture = BUDS4_PRO_EXTENDED_STATUS;
    let mut payload = capture[4..capture.len() - 3].to_vec();
    payload[at] = byte;
    frame_in(&frame::encoded(EXTENDED_STATUS, &payload))
}

fn extended_status_of(bytes: usize) -> Frame {
    let payload = &BUDS4_PRO_EXTENDED_STATUS[4..4 + bytes];
    frame_in(&frame::encoded(EXTENDED_STATUS, payload))
}

fn set(buds: &mut Buds, control: Control, value: &Value) -> Request {
    let request = buds.set_request(control, value).expect("a set it takes");
    buds.sent(request);
    request
}

fn every_control() -> Vec<(Control, Value)> {
    let mut controls = vec![
        (Control::Noise, json!("off")),
        (Control::NoiseCycle(Side::Left), json!(["off", "anc"])),
        (Control::NoiseCycle(Side::Right), json!(["off", "anc"])),
        (Control::AmbientLevel, json!(1)),
        (Control::AncLevel, json!(1)),
        (Control::Balance, json!(16)),
        (Control::Equalizer, json!("soft")),
        (Control::TouchHold(Side::Left), json!("noise")),
        (Control::TouchHold(Side::Right), json!("noise")),
    ];
    let switches = Switch::ALL.iter().copied();
    controls.extend(switches.map(|switch| (Control::Switch(switch), json!(true))));
    controls
}
