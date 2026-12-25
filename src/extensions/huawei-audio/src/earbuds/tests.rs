use serde_json::json;

use super::*;
use crate::captures::AUTO_PAUSE_OFF;
use crate::captures::BATTERY_SE_4;
use crate::captures::DOUBLE_TAP_SE_4;
use crate::captures::EQUALIZER_SE_4;
use crate::captures::LONG_TAP_SE_4;
use crate::captures::LOW_LATENCY_OFF;
use crate::captures::NOISE_ANC_DYNAMIC;
use crate::captures::NOISE_CYCLE_SE_4;
use crate::captures::SOUND_QUALITY_CONNECTIVITY;
use crate::captures::SWIPE_VOLUME;
use crate::captures::TRIPLE_TAP_SE_4;
use crate::frame;
use crate::ids;

mod accessory;
mod asking;
mod link;
mod sets;
mod view;

const FREEBUDS_5I: &str = "huawei-freebuds-5i";
const SE_4_ANC: &str = "huawei-freebuds-se-4-anc";
const STUDIO: &str = "huawei-freebuds-studio";
const FREELACE_PRO: &str = "huawei-freelace-pro";
const FREELACE_PRO_2: &str = "huawei-freelace-pro-2";

fn frame_in(bytes: &[u8]) -> Frame {
    let mut frames = Frames::default();
    frames.received(bytes);
    frames.next().expect("a whole frame")
}

fn hear(buds: &mut Earbuds, bytes: &[u8]) {
    buds.received(&frame_in(bytes));
}

fn hear_tlvs(buds: &mut Earbuds, id: Id, tlvs: &[(u8, &[u8])]) {
    hear(buds, &frame::encoded(id, tlvs).expect("a frame"));
}

fn answer_to(read: Read) -> Vec<u8> {
    let captured = match read {
        Read::Battery => BATTERY_SE_4,
        Read::About => {
            let version: &[u8] = b"1.0.1.129";
            return frame::encoded(ids::ABOUT_READ, &[(0x07, version)]).expect("a frame");
        }
        Read::Noise => NOISE_ANC_DYNAMIC,
        Read::LowLatency => LOW_LATENCY_OFF,
        Read::SoundQuality => SOUND_QUALITY_CONNECTIVITY,
        Read::AutoPause => AUTO_PAUSE_OFF,
        Read::Equalizer => EQUALIZER_SE_4,
        Read::Gesture(Gesture::DoubleTap) => DOUBLE_TAP_SE_4,
        Read::Gesture(Gesture::TripleTap) => TRIPLE_TAP_SE_4,
        Read::Gesture(Gesture::LongTap) => LONG_TAP_SE_4,
        Read::Gesture(Gesture::NoiseCycle) => NOISE_CYCLE_SE_4,
        Read::Gesture(Gesture::Swipe) => SWIPE_VOLUME,
    };
    captured.to_vec()
}

fn ready(product: &str) -> Earbuds {
    let mut buds = Earbuds::of_product(product);
    hear(&mut buds, BATTERY_SE_4);
    buds
}

fn answered_all(product: &str) -> Earbuds {
    let mut buds = Earbuds::of_product(product);
    while let Some(request) = buds.to_ask().pop() {
        let Request::Read(read) = request else {
            panic!("only reads are asked for");
        };
        buds.sent(request);
        hear(&mut buds, &answer_to(read));
    }
    buds
}

fn set(buds: &mut Earbuds, control: Control, value: &Value) -> Request {
    let request = buds.set_request(control, value).expect("a set it takes");
    buds.sent(request);
    request
}

fn chosen(buds: &Earbuds, menu: &str, part: usize) -> Value {
    buds.view()["menus"][menu]["parts"][part]["chosen"].clone()
}
