use super::*;

fn layouts(names: &[(&str, &str)]) -> Vec<Layout> {
    names
        .iter()
        .map(|(layout, variant)| Layout {
            layout: (*layout).to_string(),
            variant: (*variant).to_string(),
        })
        .collect()
}

#[test]
fn hyprlands_lists_read_as_layouts_with_their_variants() {
    let keyboard = Keyboard::of("us,de", ",nodeadkeys", "grp:alt_shift_toggle, caps:escape");
    assert_eq!(keyboard.kb_layout(), "us,de");
    assert_eq!(keyboard.kb_variant(), ",nodeadkeys");
    assert_eq!(keyboard.switch_with(), Some(SwitchKey::AltShift));
    assert_eq!(keyboard.caps(), CapsLockActs::Escape);
    let single = Keyboard::of("us", "", "");
    assert_eq!(single.layouts.len(), 1);
    assert_eq!(single.kb_variant(), "");
    assert_eq!(single.caps(), CapsLockActs::CapsLock);
}

#[test]
fn the_layout_switch_key_is_named_as_shortcut_combos() {
    assert_eq!(
        layout_switch_combos("compose:ralt,grp:alt_space_toggle"),
        ["ALT+space"]
    );
    assert!(layout_switch_combos("grp:caps_toggle").is_empty());
    assert!(layout_switch_combos("").is_empty());
}

#[test]
fn a_second_layout_brings_a_switch_key_and_the_last_one_takes_it_away() {
    let single = Keyboard::of("us", "", "compose:ralt");
    let two = single.after(&KeyboardAsk {
        layouts: Some(layouts(&[("us", ""), ("de", "")])),
        ..KeyboardAsk::default()
    });
    assert_eq!(two.kb_options(), "compose:ralt,grp:alt_space_toggle");
    let back = two.after(&KeyboardAsk {
        layouts: Some(layouts(&[("de", "")])),
        ..KeyboardAsk::default()
    });
    assert_eq!(back.kb_options(), "compose:ralt");
}

#[test]
fn a_switch_key_of_the_systems_own_stays_until_another_is_picked() {
    let system = Keyboard::of("ru,us", "", "grp:alt_caps_toggle");
    let reordered = system.after(&KeyboardAsk {
        layouts: Some(layouts(&[("us", ""), ("ru", "")])),
        ..KeyboardAsk::default()
    });
    assert_eq!(reordered.kb_options(), "grp:alt_caps_toggle");
    let picked = system.after(&KeyboardAsk {
        switch_with: Some(SwitchKey::CtrlShift),
        ..KeyboardAsk::default()
    });
    assert_eq!(picked.kb_options(), "grp:ctrl_shift_toggle");
}

#[test]
fn caps_lock_acts_as_one_thing_and_never_while_it_switches_layouts() {
    let keyboard = Keyboard::of("us", "", "ctrl:nocaps");
    let escape = keyboard.after(&KeyboardAsk {
        caps: Some(CapsLockActs::Escape),
        ..KeyboardAsk::default()
    });
    assert_eq!(escape.kb_options(), "caps:escape");
    let plain = escape.after(&KeyboardAsk {
        caps: Some(CapsLockActs::CapsLock),
        ..KeyboardAsk::default()
    });
    assert_eq!(plain.kb_options(), "");
    let switching =
        Keyboard::of("us,de", "", "caps:escape,grp:alt_space_toggle").after(&KeyboardAsk {
            switch_with: Some(SwitchKey::CapsLock),
            caps: Some(CapsLockActs::Ctrl),
            ..KeyboardAsk::default()
        });
    assert_eq!(switching.kb_options(), "grp:caps_toggle");
    let kept = Keyboard::of("us,de", "", "grp:caps_toggle").after(&KeyboardAsk {
        caps: Some(CapsLockActs::Escape),
        ..KeyboardAsk::default()
    });
    assert_eq!(kept.kb_options(), "grp:caps_toggle");
}

#[test]
fn the_accent_key_is_one_key_and_gives_way_to_a_layout_that_needs_right_alt() {
    let keyboard = Keyboard::of("us", "", "compose:menu,caps:escape");
    assert_eq!(keyboard.accent(), None);
    let asked = |accent| {
        keyboard.after(&KeyboardAsk {
            accent: Some(accent),
            ..KeyboardAsk::default()
        })
    };
    let mut right_alt = asked(AccentKey::RightAlt);
    assert_eq!(right_alt.kb_options(), "caps:escape,compose:ralt");
    assert_eq!(right_alt.accent(), Some(AccentKey::RightAlt));
    right_alt.keep_right_alt_for_letters();
    assert_eq!(right_alt.kb_options(), "caps:escape");
    assert_eq!(asked(AccentKey::Off).accent(), Some(AccentKey::Off));
    let mut right_ctrl = asked(AccentKey::RightCtrl);
    right_ctrl.keep_right_alt_for_letters();
    assert_eq!(right_ctrl.accent(), Some(AccentKey::RightCtrl));
}

#[test]
fn names_outside_the_choices_are_bad_requests() {
    assert_eq!(
        "alt_space".parse::<SwitchKey>().unwrap(),
        SwitchKey::AltSpace
    );
    assert_eq!(
        "escape".parse::<CapsLockActs>().unwrap(),
        CapsLockActs::Escape
    );
    assert_eq!(
        "win_space".parse::<SwitchKey>().unwrap_err().code,
        "bad_request"
    );
    assert_eq!(
        "shift".parse::<CapsLockActs>().unwrap_err().code,
        "bad_request"
    );
}
