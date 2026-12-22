use super::*;

fn line(key: &str, name: &str, value: &str) -> Value {
    json!({"key": key, "name": name, "value": value})
}

fn any_value_of(control: Control) -> Value {
    match control {
        Control::NoiseCancelling | Control::Multipoint | Control::VoicePrompts => json!(true),
        Control::CncLevel | Control::Eq(_) => json!(1),
        Control::Mode => json!("quiet"),
        Control::Language => json!("en_us"),
        Control::AutoOff => json!("20"),
        Control::Shortcut => json!("nothing"),
        Control::Anr | Control::SelfVoice => json!("off"),
    }
}

#[test]
fn nothing_is_set_before_the_link_is_ready() {
    let headset = Headset::connecting(Model::Qc45);
    for control in Control::ALL {
        let refused = headset.set_request(control, &any_value_of(control));
        assert_eq!(refused, Err(Refused::NotReady), "{control:?}");
    }
}

#[test]
fn a_model_with_no_hardware_report_shows_what_it_reports_and_takes_no_set() {
    let answers = [
        captures::QC45_BATTERY,
        captures::QC45_MODE_AWARE,
        captures::ULTRA2_CNC,
        captures::ULTRA2_EQ,
        captures::ULTRA2_MULTIPOINT_ON,
        captures::SELF_VOICE_MEDIUM,
        captures::ULTRA2_FIRMWARE,
    ];
    let headset = linked(Model::Unreported(Kind::Headphones), &answers);
    for control in Control::ALL {
        let refused = headset.set_request(control, &any_value_of(control));
        assert_eq!(refused, Err(Refused::NotOnThisModel(control.word())));
    }
    let view = headset.view();
    let status = json!([
        line("mode", "Mode", "Aware"),
        line("cnc_level", "Noise cancellation level", "11 of 11"),
        line("eq", "Equalizer", "Bass 0 · Mid -2 · Treble -6"),
        line("multipoint", "Multipoint", "On"),
        line("self_voice", "Self voice", "Medium"),
    ]);
    assert_eq!(view["status"], status);
    assert_eq!(
        view["about"],
        json!([line("firmware", "Firmware version", "8.2.20+g34cf029")])
    );
    assert_eq!(view["switches"], json!({}));
    for control in [
        "mode",
        "cnc_level",
        "eq_bass",
        "self_voice",
        "anr",
        "shortcut",
    ] {
        assert_eq!(view[control], Value::Null, "{control}");
    }
}

#[test]
fn a_qc45_changes_modes_and_self_voice_and_only_shows_the_rest() {
    let headset = linked(Model::Qc45, &QC45_ANSWERS);
    let view = headset.view();
    let status = json!([
        line("cnc_level", "Noise cancellation level", "11 of 11"),
        line("eq", "Equalizer", "Bass 0 · Mid -2 · Treble -6"),
        line("multipoint", "Multipoint", "On"),
    ]);
    assert_eq!(view["status"], status);
    assert_eq!(view["self_voice"]["chosen"], "medium");
    assert_eq!(view["eq_bass"], Value::Null);
    let refused = headset.set_request(Control::Eq(Band::Bass), &json!(1));
    assert_eq!(refused, Err(Refused::NotOnThisModel("eq_bass")));
    let refused = headset.set_request(Control::Anr, &json!("off"));
    assert_eq!(refused, Err(Refused::NotOnThisModel("anr")));
}

#[test]
fn the_700_shows_multipoint_and_auto_off_without_a_control_for_them() {
    let headset = linked(Model::Nc700, &NC700_ANSWERS);
    let view = headset.view();
    let status = json!([
        line("multipoint", "Multipoint", "On"),
        line("auto_off", "Auto-off", "3 hours"),
    ]);
    assert_eq!(view["status"], status);
    assert_eq!(view["auto_off"], Value::Null);
    assert_eq!(view["mode"], Value::Null);
    let refused = headset.set_request(Control::Multipoint, &json!(false));
    assert_eq!(refused, Err(Refused::NotOnThisModel("multipoint")));
}

#[test]
fn an_unknown_model_is_asked_for_battery_and_firmware_and_offers_no_control() {
    let mut headset = Headset::connecting(Model::Unknown);
    let mut asked = Vec::new();
    loop {
        let requests = ask(&mut headset);
        if requests.is_empty() {
            break;
        }
        for request in &requests {
            answer(&mut headset, *request, &[captures::QC35_BATTERY]);
        }
        asked.extend(requests);
    }
    let common = [
        Question::Version,
        Question::Product,
        Question::Battery,
        Question::Firmware,
    ];
    assert_eq!(asked, common.map(Request::Ask));
    let view = headset.view();
    assert_eq!(view["battery"]["single"], 70);
    assert_eq!(view["status"], json!([]));
    assert_eq!(view["switches"], json!({}));
}

#[test]
fn a_control_the_headphones_did_not_report_has_no_row_and_takes_no_set() {
    let headset = linked(Model::Qc35, &[captures::QC35_BATTERY]);
    let view = headset.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["switches"], json!({}));
    for control in [
        Control::Anr,
        Control::SelfVoice,
        Control::AutoOff,
        Control::Shortcut,
    ] {
        assert_eq!(view[control.word()], Value::Null);
        let refused = headset.set_request(control, &any_value_of(control));
        assert_eq!(refused, Err(Refused::NotReported(control.word())));
    }
}

#[test]
fn a_switch_the_device_says_cannot_be_switched_has_no_row() {
    let answers = [captures::NC700_MULTIPOINT, captures::ULTRA2_CNC];
    let headset = linked(Model::Ultra2Headphones, &answers);
    assert_eq!(headset.view()["switches"], json!({}));
    let refused = headset.set_request(Control::Multipoint, &json!(false));
    assert_eq!(refused, Err(Refused::NotReported("multipoint")));
    let prompts = [captures::ULTRA2_PROMPTS];
    let fixed = linked(Model::Qc35, &prompts);
    assert_eq!(fixed.view()["switches"], json!({}));
    assert_eq!(fixed.view()["language"]["chosen"], "en_us");
}

#[test]
fn a_band_whose_range_is_not_centred_on_zero_is_left_out() {
    let mut headset = linked(Model::Nc700, &NC700_ANSWERS);
    hear(&mut headset, "01 07 03 04 f6 05 00 00");
    assert_eq!(headset.view()["eq_bass"], Value::Null);
    let refused = headset.set_request(Control::Eq(Band::Bass), &json!(1));
    assert_eq!(refused, Err(Refused::NotReported("eq_bass")));
}
