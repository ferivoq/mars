use super::*;
use crate::captures::BATTERY_PUSH_SE_4;

const SERIAL_PORT_IN_CAPITALS: &str = "00001101-0000-1000-8000-00805F9B34FB";
const AUDIO_SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";

#[test]
fn earbuds_are_ready_only_once_a_battery_frame_is_heard() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    for read in [Read::About, Read::Noise, Read::LowLatency] {
        hear(&mut buds, &answer_to(read));
        assert_eq!(buds.view()["link"], "connecting", "{read:?}");
    }
    hear(&mut buds, BATTERY_SE_4);
    assert_eq!(buds.view()["link"], "ready");
}

#[test]
fn a_battery_push_makes_them_ready_too() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    hear(&mut buds, BATTERY_PUSH_SE_4);
    assert_eq!(buds.link(), Link::Ready);
}

#[test]
fn a_device_without_the_serial_port_service_is_unsupported() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    buds.services_read(&[AUDIO_SINK.to_string()]);
    assert_eq!(buds.view()["link"], "unsupported");
    assert!(!buds.wants_a_link());
}

#[test]
fn a_device_listing_the_serial_port_service_keeps_connecting() {
    let mut buds = Earbuds::of_product(SE_4_ANC);
    buds.services_read(&[AUDIO_SINK.to_string(), SERIAL_PORT_IN_CAPITALS.to_string()]);
    assert_eq!(buds.view()["link"], "connecting");
    assert!(buds.wants_a_link());
}

#[test]
fn a_lost_link_forgets_everything_the_earbuds_said() {
    let mut buds = answered_all(FREEBUDS_5I);
    set(&mut buds, Control::Noise, &json!("off"));
    hear_tlvs(&mut buds, ids::NOISE_WRITE, &[(2, &[3])]);
    buds.link_lost(Instant::now());
    assert_eq!(buds.view(), Earbuds::of_product(FREEBUDS_5I).view());
    assert_eq!(buds.to_ask(), [Request::Read(Read::Battery)]);
}
