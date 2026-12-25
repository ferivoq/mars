use super::*;

#[test]
fn a_tone_nobody_knows_shows_no_pick() {
    let parts = with(SMALL_SPEAKER, part(OLD_TONE, SET, &[7]));
    let view = ready(&parts).view();
    assert_eq!(view["tone"]["chosen"], Value::Null);
    assert_eq!(view["tone"]["options"], tones("")["options"]);
}

#[test]
fn a_value_of_the_wrong_length_hides_its_control() {
    let wrong: [(&[Part], Part, &str); 5] = [
        (SMALL_SPEAKER, part(OLD_TONE, SET, &[1, 0]), "tone"),
        (SMALL_SPEAKER, part(OLD_TONE, SET, &[]), "tone"),
        (HOME_SPEAKER, part(NEW_PLACEMENT, SET, &[0, 0]), "placement"),
        (HEADPHONES, part(NEW_NOISE, PUSHED, &[]), "noise"),
        (
            HEADPHONES,
            part(PRESERVATION, SET, &[2, 2]),
            "battery_preservation",
        ),
    ];
    for (parts, changed, control) in wrong {
        let view = ready(&with(parts, changed)).view();
        assert_eq!(view[control], Value::Null, "{control}");
    }
}

#[test]
fn a_switch_that_is_neither_on_nor_off_is_not_shown() {
    let parts = with(HEADPHONES, part(NEW_TOUCH_LOCK, PUSHED, &[2]));
    assert_eq!(ready(&parts).view()["switches"], json!({}));
    let parts = with(SMALL_SPEAKER, part(OLD_STACK, PUSHED, &[4]));
    assert_eq!(ready(&parts).view()["switches"], json!({}));
}

#[test]
fn a_noise_level_past_a_hundred_is_not_shown_and_the_mode_still_is() {
    let parts = with(HEADPHONES, part(NEW_CANCELLING, SET, &[101]));
    let view = ready(&parts).view();
    assert_eq!(view["noise"]["chosen"], "anc");
    assert_eq!(view["anc_level"], Value::Null);
}

#[test]
fn five_real_bands_in_the_bass_and_treble_part_show_no_bass_and_treble() {
    let parts = with(HOME_SPEAKER, part(NEW_TWO_BAND, PUSHED, &[4, 5, 5, 5, 6]));
    let view = ready(&parts).view();
    assert_eq!(view["bass"], Value::Null);
    assert_eq!(view["treble"], Value::Null);
    assert_eq!(view["placement"]["chosen"], "back_wall");
}

#[test]
fn an_equalizer_scheme_nobody_knows_shows_nothing_of_the_equalizer() {
    let unknown: [&'static [u8]; 3] = [
        &[0xfe, 3, 1, 0, 1, 0, 1, 7],
        &[5, 1, 1],
        &[0xff, 3, 1, 9, 1, 0, 1, 7],
    ];
    for unknown in unknown {
        let parts = with(HEADPHONES, part(NEW_EQUALIZER, PUSHED, unknown));
        let view = ready(&parts).view();
        assert_eq!(view["eq"], Value::Null);
        assert_eq!(view["eq_slot"], Value::Null);
        assert_eq!(view["eq_bands"], Value::Null);
        assert_eq!(view["noise"]["chosen"], "anc");
    }
}

#[test]
fn a_preset_nobody_knows_shows_no_pick_among_the_presets() {
    let parts = with(
        HEADPHONES,
        part(NEW_EQUALIZER, PUSHED, &[0xff, 3, 0, 0, 1, 8, 1, 7]),
    );
    let view = ready(&parts).view();
    assert_eq!(view["eq"]["chosen"], Value::Null);
    assert_eq!(view["eq"]["options"].as_array().map(Vec::len), Some(8));
    assert_eq!(view["eq_slot"]["chosen"], "1");
}

#[test]
fn custom_bands_that_do_not_read_as_five_levels_are_not_shown() {
    let parts = with(HEADPHONES, part(NEW_CUSTOM_EQ, SET, &[5, 5, 6, 7, 11]));
    let view = ready(&parts).view();
    assert_eq!(view["eq"]["chosen"], "custom");
    assert_eq!(view["eq_bands"], Value::Null);
}

#[test]
fn the_battery_and_about_lines_show_only_what_reads_well() {
    let parts = with(SMALL_SPEAKER, part(BATTERY, READ, &[101]));
    let parts = with(&parts, part(FIRMWARE, READ, &[0xff, 0xfe]));
    let view = ready(&parts).view();
    assert_eq!(view["battery"], battery(None));
    assert_eq!(
        view["about"],
        json!([line("model", "Model", "Small speaker")])
    );
}
