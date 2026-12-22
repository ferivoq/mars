use mars_ext_accessory::Accessory;
use mars_ext_accessory::SERIAL_PORT_SERVICE;
use serde_json::Value;
use serde_json::json;

use super::*;
use crate::captures::LIBERTY_3_PRO_STATE;
use crate::captures::LIBERTY_4_NC_STATE;
use crate::captures::LIFE_P3_STATE;
use crate::captures::LIFE_Q30_STATE;
use crate::captures::P40I_STATE;
use crate::captures::SPACE_ONE_STATE;
use crate::command;
use crate::frame;

mod end_to_end;
mod link;
mod models;
mod sets;
mod unanswered;
mod view;

const LIBERTY_4_NC_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3947";
const LIBERTY_3_PRO_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3952";
const LIFE_P3_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3939";
const P40I_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3955";
const SPACE_ONE_SERVICE: &str = "0cf12d31-fac3-4553-bd80-d6832e7b3035";
const LIFE_Q30_PRODUCT: &str = "anker-soundcore-life-q30";
const LIBERTY_4_NC_PRODUCT: &str = "anker-soundcore-liberty-4-nc";

fn connected(product: &str, service: &str) -> Soundcore {
    let mut accessory = Soundcore::of_product(product);
    accessory.services_read(&[service.to_string()]);
    accessory
}

fn frame_in(bytes: &[u8]) -> Frame {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.next().expect("a frame")
}

fn hear(accessory: &mut Soundcore, bytes: &[u8]) {
    accessory.received(&frame_in(bytes));
}

fn push(accessory: &mut Soundcore, id: frame::Command, body: &[u8]) {
    hear(accessory, &frame::from_device(id, body));
}

fn ready(product: &str, service: &str, capture: &[u8]) -> Soundcore {
    let mut accessory = connected(product, service);
    hear(&mut accessory, capture);
    accessory
}

fn liberty_4_nc() -> Soundcore {
    ready(
        LIBERTY_4_NC_PRODUCT,
        LIBERTY_4_NC_SERVICE,
        LIBERTY_4_NC_STATE,
    )
}

fn liberty_3_pro() -> Soundcore {
    ready("", LIBERTY_3_PRO_SERVICE, LIBERTY_3_PRO_STATE)
}

fn life_p3() -> Soundcore {
    ready("", LIFE_P3_SERVICE, LIFE_P3_STATE)
}

fn life_q30() -> Soundcore {
    ready(LIFE_Q30_PRODUCT, SERIAL_PORT_SERVICE, LIFE_Q30_STATE)
}

fn patched(capture: &[u8], at: usize, byte: u8) -> Vec<u8> {
    let mut body = frame_in(capture).body;
    body[at] = byte;
    frame::from_device(command::STATE, &body)
}

fn set(accessory: &Soundcore, word: &str, value: &Value) -> Result<Request, Refused> {
    let control = Soundcore::control(word).expect("a control");
    accessory.set_request(control, value)
}

fn apply(accessory: &mut Soundcore, word: &str, value: &Value) -> Vec<u8> {
    let request = set(accessory, word, value).expect("a request");
    let bytes = Soundcore::framed(request).expect("a frame");
    accessory.sent(request);
    bytes
}
