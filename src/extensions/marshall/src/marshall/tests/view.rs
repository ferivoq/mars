use super::*;

#[test]
fn a_small_speaker_shows_its_tone_and_stack_mode() {
    let expected = json!({
        "link": "ready",
        "battery": battery(Some(80)),
        "charging": not_charging(),
        "tone": tones("marshall"),
        "noise": null,
        "anc_level": null,
        "transparency_level": null,
        "bass": null,
        "treble": null,
        "eq": null,
        "eq_slot": null,
        "eq_bands": null,
        "placement": null,
        "battery_preservation": null,
        "switches": {"stack": false},
        "about": [
            line("model", "Model", "Small speaker"),
            line("firmware", "Firmware version", "1.2.3"),
        ],
        "ringing": false,
    });
    assert_eq!(ready(SMALL_SPEAKER).view(), expected);
}

#[test]
fn a_home_speaker_shows_bass_treble_placement_and_night_mode() {
    let placements = [
        ("edge_wall", "At the edge, by a wall"),
        ("edge_corner", "At the edge, in a corner"),
        ("edge_open", "At the edge, in the open"),
        ("back_wall", "Set back, by a wall"),
        ("back_corner", "Set back, in a corner"),
        ("back_open", "Set back, in the open"),
    ];
    let expected = json!({
        "link": "ready",
        "battery": battery(None),
        "charging": not_charging(),
        "tone": null,
        "noise": null,
        "anc_level": null,
        "transparency_level": null,
        "bass": {"value": 4, "max": 10},
        "treble": {"value": 6, "max": 10},
        "eq": null,
        "eq_slot": null,
        "eq_bands": null,
        "placement": choice("back_wall", &placements),
        "battery_preservation": null,
        "switches": {"night_mode": false},
        "about": [line("firmware", "Firmware version", "7.0")],
        "ringing": false,
    });
    assert_eq!(ready(HOME_SPEAKER).view(), expected);
}

#[test]
fn headphones_show_noise_control_the_equalizer_and_their_switches() {
    let modes = [
        ("anc", "Noise cancellation"),
        ("transparency", "Transparency"),
        ("off", "Off"),
    ];
    let presets = [
        ("flat", "Flat"),
        ("rock", "Rock"),
        ("metal", "Metal"),
        ("pop", "Pop"),
        ("hip_hop", "Hip-hop"),
        ("electronic", "Electronic"),
        ("jazz", "Jazz"),
        ("custom", "Custom"),
    ];
    let slots = [
        ("1", "Equalizer 1"),
        ("2", "Equalizer 2"),
        ("3", "Equalizer 3"),
    ];
    let levels = [
        ("none", "None"),
        ("standard", "Standard"),
        ("medium", "Medium"),
        ("max", "Max"),
    ];
    let expected = json!({
        "link": "ready",
        "battery": battery(Some(55)),
        "charging": not_charging(),
        "tone": null,
        "noise": choice("anc", &modes),
        "anc_level": {"value": 70, "max": 100},
        "transparency_level": null,
        "bass": null,
        "treble": null,
        "eq": choice("custom", &presets),
        "eq_slot": choice("2", &slots),
        "eq_bands": [
            band("eq_band_1", "160 Hz", 5),
            band("eq_band_2", "400 Hz", 5),
            band("eq_band_3", "1 kHz", 6),
            band("eq_band_4", "2.5 kHz", 7),
            band("eq_band_5", "6.25 kHz", 8),
        ],
        "placement": null,
        "battery_preservation": choice("medium", &levels),
        "switches": {"touch_lock": true},
        "about": [],
        "ringing": false,
    });
    assert_eq!(ready(HEADPHONES).view(), expected);
}

#[test]
fn a_stack_mode_that_failed_is_a_refusal_in_plain_words_under_the_switch() {
    let failed = [
        (3, false, "Stack mode didn't start"),
        (2, true, "Stack mode didn't stop"),
    ];
    for (byte, on, message) in failed {
        let mut accessory = ready(SMALL_SPEAKER);
        assert_eq!(accessory.view().get("refused"), None);
        hear(&mut accessory, OLD_STACK, &[byte]);
        let view = accessory.view();
        assert_eq!(view["switches"], json!({"stack": on}));
        assert_eq!(
            view["refused"],
            json!({"control": "stack", "message": message})
        );
        hear(&mut accessory, OLD_STACK, &[u8::from(on)]);
        assert_eq!(accessory.view().get("refused"), None);
    }
}

#[test]
fn each_noise_level_shows_only_in_its_own_mode() {
    let mut accessory = ready(HEADPHONES);
    hear(&mut accessory, NEW_NOISE, &[2]);
    let view = accessory.view();
    assert_eq!(view["noise"]["chosen"], "transparency");
    assert_eq!(view["anc_level"], Value::Null);
    assert_eq!(view["transparency_level"], json!({"value": 30, "max": 100}));
    hear(&mut accessory, NEW_NOISE, &[0]);
    let view = accessory.view();
    assert_eq!(view["noise"]["chosen"], "off");
    assert_eq!(view["anc_level"], Value::Null);
    assert_eq!(view["transparency_level"], Value::Null);
}

#[test]
fn the_first_slot_of_the_first_scheme_offers_the_slots_and_no_preset() {
    let parts = [
        part(OLD_EQUALIZER, PUSHED, &[0, 2, 1]),
        part(OLD_CUSTOM_EQ, SET, &[1, 2, 3, 4, 5]),
    ];
    let mut accessory = present(&parts);
    assert_eq!(answer(&mut accessory, &parts), [OLD_EQUALIZER]);
    let view = accessory.view();
    assert_eq!(view["eq"], Value::Null);
    assert_eq!(view["eq_slot"]["chosen"], "1");
    assert_eq!(view["eq_bands"], Value::Null);
    hear(&mut accessory, OLD_EQUALIZER, &[1, 2, 1]);
    assert_eq!(accessory.view()["eq"]["chosen"], "rock");
    hear(&mut accessory, OLD_EQUALIZER, &[2, 2, 1]);
    assert_eq!(answer(&mut accessory, &parts), [OLD_CUSTOM_EQ]);
    let view = accessory.view();
    assert_eq!(view["eq"]["chosen"], "custom");
    assert_eq!(view["eq_slot"]["chosen"], "3");
    assert_eq!(view["eq_bands"][0], band("eq_band_1", "160 Hz", 1));
}

#[test]
fn custom_is_offered_only_where_the_device_says_it_has_it() {
    let boosts: &[u8] = &[0xff, 2, 0, 1, 0, 5, 3];
    let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, boosts));
    let view = ready(&parts).view();
    let keys: Vec<&str> = view["eq"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|option| option["key"].as_str())
        .collect();
    assert_eq!(
        keys,
        [
            "flat",
            "bass_boost",
            "mid_boost",
            "treble_boost",
            "mid_reduction"
        ]
    );
    assert_eq!(view["eq"]["chosen"], "mid_reduction");
    assert_eq!(view["eq_slot"]["options"].as_array().map(Vec::len), Some(2));
}

#[test]
fn nothing_names_a_serial_number() {
    for parts in [SMALL_SPEAKER, HOME_SPEAKER, HEADPHONES] {
        let view = ready(parts).view().to_string();
        assert!(!view.contains("serial"));
        assert!(!view.contains("Serial"));
    }
}
