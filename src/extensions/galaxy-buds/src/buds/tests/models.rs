use serde_json::json;

use super::*;
use crate::captures::BUDS_FE_EXTENDED_STATUS;
use crate::captures::BUDS2_EXTENDED_STATUS;
use crate::captures::BUDS2_PRO_EXTENDED_STATUS;
use crate::forbidden;
use crate::settings::Sides;
use crate::switch::Flag;

const STATUS: u8 = 0x60;
const BUDS4_STATUS_BYTES: usize = 60;
const REVISION_AT: usize = 0;
const NOISE_WITH_ONE_EARBUD_AT: usize = 28;
const NOT_CHARGING: [bool; 3] = [false; 3];
const NOISE_WITH_ONE_EARBUD: Control = Control::Switch(Switch::Flag(Flag::NoiseWithOneEarbud));
const LEFT_OUT: [u16; 9] = [
    0x0101, 0x0102, 0x0116, BUDS_PRO, 0x0142, 0x014d, 0x015b, 0x016b, 0x3801,
];

fn three_modes() -> Value {
    json!([
        {"key": "off", "name": "Off"},
        {"key": "anc", "name": "Noise canceling"},
        {"key": "ambient", "name": "Ambient sound"},
    ])
}

fn four_modes() -> Value {
    json!([
        {"key": "off", "name": "Off"},
        {"key": "anc", "name": "Noise canceling"},
        {"key": "ambient", "name": "Ambient sound"},
        {"key": "adaptive", "name": "Adaptive"},
    ])
}

fn presets() -> Value {
    json!([
        {"key": "normal", "name": "Normal"},
        {"key": "bass_boost", "name": "Bass boost"},
        {"key": "soft", "name": "Soft"},
        {"key": "dynamic", "name": "Dynamic"},
        {"key": "clear", "name": "Clear"},
        {"key": "treble_boost", "name": "Treble boost"},
    ])
}

fn holding_noise(options: &Value) -> Value {
    json!({
        "left": {"chosen": "noise", "options": options},
        "right": {"chosen": "noise", "options": options},
    })
}

fn four_hold_actions() -> Value {
    json!([
        {"key": "voice_assistant", "name": "Voice assistant"},
        {"key": "noise", "name": "Noise control"},
        {"key": "volume", "name": "Volume"},
        {"key": "spotify", "name": "Spotify"},
    ])
}

fn two_hold_actions() -> Value {
    json!([
        {"key": "voice_assistant", "name": "Voice assistant"},
        {"key": "noise", "name": "Noise control"},
    ])
}

fn battery(left: u8, right: u8, case: Option<u8>) -> Value {
    json!({"single": null, "left": left, "right": right, "case": case})
}

fn charging([left, right, case]: [bool; 3]) -> Value {
    json!({"single": false, "left": left, "right": right, "case": case})
}

fn listed(view: &Value, control: Control) -> bool {
    let value = match control {
        Control::Noise => &view["noise"],
        Control::NoiseCycle(_) => &view["noise_cycle"],
        Control::AmbientLevel => &view["ambient_level"],
        Control::AncLevel => &view["anc_level"],
        Control::Balance => &view["balance"],
        Control::Equalizer => &view["eq"],
        Control::TouchHold(_) => &view["touch_hold"],
        Control::Switch(switch) => &view["switches"][switch.word()],
    };
    !value.is_null()
}

fn id_framed(request: Request) -> u8 {
    request.frame().expect("a request that may be sent")[3]
}

fn ids_taken(buds: &Buds) -> Vec<u8> {
    let view = buds.view();
    let mut ids = Vec::new();
    for (control, value) in every_control() {
        let asked = buds.set_request(control, &value);
        assert_eq!(asked.is_ok(), listed(&view, control), "{control:?}");
        match asked {
            Ok(request) => ids.push(id_framed(request)),
            Err(refused) => {
                assert_eq!(refused, Refused::NotOnThisModel(control.word()));
            }
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[test]
fn the_buds2_capture_gives_a_topic_with_exactly_what_buds2_have() {
    assert_eq!(
        ready_with(BUDS2, BUDS2_EXTENDED_STATUS).view(),
        json!({
            "link": "ready",
            "battery": battery(100, 100, Some(51)),
            "charging": charging(NOT_CHARGING),
            "noise": {"chosen": "anc", "options": three_modes()},
            "noise_cycle": null,
            "ambient_level": {"value": 1, "max": 2},
            "anc_level": null,
            "balance": {"value": 16, "max": 32},
            "eq": {"chosen": "dynamic", "options": presets()},
            "touch_hold": holding_noise(&four_hold_actions()),
            "switches": {"noise_with_one_earbud": false},
            "about": null,
            "ringing": false,
        })
    );
}

#[test]
fn the_buds2_pro_capture_gives_a_topic_with_exactly_what_buds2_pro_have() {
    assert_eq!(
        ready_with(BUDS2_PRO, BUDS2_PRO_EXTENDED_STATUS).view(),
        json!({
            "link": "ready",
            "battery": battery(100, 100, Some(88)),
            "charging": charging(NOT_CHARGING),
            "noise": {"chosen": "off", "options": three_modes()},
            "noise_cycle": null,
            "ambient_level": null,
            "anc_level": null,
            "balance": {"value": 16, "max": 32},
            "eq": {"chosen": "bass_boost", "options": presets()},
            "touch_hold": holding_noise(&four_hold_actions()),
            "switches": {"voice_detect": true, "noise_with_one_earbud": true},
            "about": null,
            "ringing": false,
        })
    );
}

#[test]
fn the_buds_fe_capture_gives_a_topic_with_battery_and_noise_modes_only() {
    assert_eq!(
        ready_with(BUDS_FE, BUDS_FE_EXTENDED_STATUS).view(),
        json!({
            "link": "ready",
            "battery": battery(58, 89, None),
            "charging": charging(NOT_CHARGING),
            "noise": {"chosen": "off", "options": three_modes()},
            "noise_cycle": null,
            "ambient_level": null,
            "anc_level": null,
            "balance": null,
            "eq": null,
            "touch_hold": null,
            "switches": {},
            "about": null,
            "ringing": false,
        })
    );
}

#[test]
fn a_buds4_status_gives_a_topic_with_exactly_what_buds4_have() {
    let mut buds = connecting(BUDS4);
    buds.received(&extended_status_of(BUDS4_STATUS_BYTES));
    assert_eq!(
        buds.view(),
        json!({
            "link": "ready",
            "battery": battery(70, 89, None),
            "charging": charging(NOT_CHARGING),
            "noise": {"chosen": "anc", "options": four_modes()},
            "noise_cycle": {
                "left": ["anc", "ambient"],
                "right": ["anc", "adaptive"],
                "modes": four_modes(),
                "at_least": 2,
            },
            "ambient_level": null,
            "anc_level": null,
            "balance": {"value": 16, "max": 32},
            "eq": {"chosen": "normal", "options": presets()},
            "touch_hold": holding_noise(&two_hold_actions()),
            "switches": {
                "noise_with_one_earbud": false,
                "adjust_sound_to_fit": true,
                "in_ear_calls": true,
                "media_controls": true,
                "answer_calls": true,
                "decline_calls": true,
            },
            "about": [],
            "ringing": false,
        })
    );
}

#[test]
fn each_model_takes_the_controls_its_topic_lists_and_sends_only_their_ids() {
    let ids_of: [(u16, &[u8]); 6] = [
        (BUDS2, &[0x6f, 0x78, 0x84, 0x86, 0x8f, 0x92]),
        (BUDS2_PRO, &[0x6f, 0x78, 0x7a, 0x86, 0x8f, 0x92]),
        (BUDS_FE, &[0x78]),
        (BUDS3_PRO, &[0x6f, 0x78, 0x7a, 0x83, 0x86, 0x8f, 0x92]),
        (
            BUDS4,
            &[0x6e, 0x6f, 0x78, 0x79, 0x86, 0x8f, 0x90, 0x92, 0xda],
        ),
        (
            BUDS4_PRO,
            &[
                0x6c, 0x6e, 0x6f, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x86, 0x8f, 0x90, 0x92, 0xda, 0xde,
            ],
        ),
    ];
    for (model, ids) in ids_of {
        let buds = ready(model);
        let taken = ids_taken(&buds);
        assert_eq!(taken, ids, "{model:#06x}");
        for id in taken {
            assert!(!forbidden::never_sent(id), "{model:#06x} {id:#04x}");
        }
        let ring = buds.ring_request(true).expect("ready earbuds ring");
        assert!(!forbidden::never_sent(id_framed(ring)), "{model:#06x}");
    }
}

#[test]
fn a_model_left_out_shows_no_control_and_reads_nothing_it_is_sent() {
    for id in LEFT_OUT {
        let model = Model::known(Some(id), "");
        let mut buds = Buds::connecting(model);
        buds.identified(model);
        buds.received(&frame_in(BUDS4_PRO_EXTENDED_STATUS));
        buds.received(&frame_in(&frame::encoded(
            STATUS,
            &[1, 80, 75, 1, 1, 0x13, 60, 0],
        )));
        assert_eq!(
            buds.view(),
            json!({
                "link": "unsupported",
                "battery": {"single": null, "left": null, "right": null, "case": null},
                "charging": charging(NOT_CHARGING),
                "noise": null,
                "noise_cycle": null,
                "ambient_level": null,
                "anc_level": null,
                "balance": null,
                "eq": null,
                "touch_hold": null,
                "switches": null,
                "about": null,
                "ringing": false,
            }),
            "{id:#06x}"
        );
        for (control, value) in every_control() {
            let asked = buds.set_request(control, &value);
            assert_eq!(asked, Err(Refused::UnsupportedModel), "{control:?}");
        }
        assert!(buds.details_to_ask().is_empty());
    }
}

#[test]
fn only_the_models_whose_charging_byte_is_known_show_who_charges() {
    let status = frame_in(&frame::encoded(STATUS, &[1, 80, 75, 1, 1, 0x13, 60, 0x15]));
    for model in [BUDS2, BUDS2_PRO, BUDS_FE] {
        let mut buds = ready(model);
        buds.received(&status);
        let view = buds.view();
        assert_eq!(view["battery"], battery(80, 75, Some(60)), "{model:#06x}");
        assert_eq!(view["charging"], charging(NOT_CHARGING), "{model:#06x}");
    }
    for model in [BUDS3_PRO, BUDS4, BUDS4_PRO] {
        let mut buds = ready(model);
        buds.received(&status);
        let view = buds.view();
        assert_eq!(view["battery"], battery(80, 75, Some(60)), "{model:#06x}");
        assert_eq!(view["charging"], charging([true; 3]), "{model:#06x}");
    }
}

#[test]
fn buds2_before_status_revision_3_have_no_noise_with_one_earbud_switch() {
    let capture = BUDS2_EXTENDED_STATUS;
    let mut payload = capture[4..capture.len() - 3].to_vec();
    payload[NOISE_WITH_ONE_EARBUD_AT] = 1;
    let mut buds = connecting(BUDS2);
    buds.received(&frame_in(&frame::encoded(EXTENDED_STATUS, &payload)));
    assert_eq!(buds.view()["switches"]["noise_with_one_earbud"], true);
    assert!(
        buds.set_request(NOISE_WITH_ONE_EARBUD, &json!(false))
            .is_ok()
    );
    payload[REVISION_AT] = 2;
    buds.received(&frame_in(&frame::encoded(EXTENDED_STATUS, &payload)));
    assert_eq!(buds.view()["switches"], json!({}));
    assert_eq!(
        buds.set_request(NOISE_WITH_ONE_EARBUD, &json!(false)),
        Err(Refused::NotReported("noise_with_one_earbud"))
    );
}

#[test]
fn buds2_hold_for_volume_on_both_sides_or_neither() {
    let mut buds = ready_with(BUDS2, BUDS2_EXTENDED_STATUS);
    let left = Control::TouchHold(Side::Left);
    let right = Control::TouchHold(Side::Right);
    let hold_set = |left, right| {
        Request::Set(Setting::TouchHold {
            actions: Sides { left, right },
            assistants: None,
        })
    };
    assert_eq!(set(&mut buds, left, &json!("spotify")), hold_set(4, 2));
    assert_eq!(set(&mut buds, left, &json!("volume")), hold_set(3, 3));
    assert_eq!(buds.view()["touch_hold"]["right"]["chosen"], "volume");
    assert_eq!(set(&mut buds, right, &json!("spotify")), hold_set(2, 4));
    assert_eq!(buds.view()["touch_hold"]["left"]["chosen"], "noise");
}

#[test]
fn a_model_with_three_noise_modes_takes_no_adaptive_and_buds_fe_take_no_preset() {
    let three_modes = Refused::BadValue {
        control: "noise",
        takes: "one of off, anc, ambient".into(),
    };
    for model in [BUDS2, BUDS2_PRO, BUDS_FE] {
        let asked = ready(model).set_request(Control::Noise, &json!("adaptive"));
        assert_eq!(asked.as_ref(), Err(&three_modes), "{model:#06x}");
    }
    for model in [BUDS3_PRO, BUDS4, BUDS4_PRO] {
        let asked = ready(model).set_request(Control::Noise, &json!("adaptive"));
        assert!(asked.is_ok(), "{model:#06x}");
    }
    assert_eq!(
        ready(BUDS_FE).set_request(Control::Equalizer, &json!("soft")),
        Err(Refused::NotOnThisModel("eq"))
    );
    assert_eq!(
        ready(BUDS2).set_request(Control::AmbientLevel, &json!(3)),
        Err(Refused::BadValue {
            control: "ambient_level",
            takes: "a level from 0 to 2".into(),
        })
    );
}
