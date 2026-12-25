use serde_json::json;

use super::*;

fn presets_listed(earphones: &Earphones) -> usize {
    let entry = earphones.view();
    entry["eq"]["options"].as_array().map_or(0, Vec::len)
}

#[test]
fn the_equalizer_takes_the_presets_the_model_offers_and_no_other() {
    let buds_2a = ready("nothing-cmf-buds-2a");
    let rock = Request::Set(Setting::Preset(Preset::Rock));
    assert_eq!(set(&buds_2a, "eq", &json!("rock")), Ok(rock));
    let dirac = Request::Set(Setting::Preset(Preset::Dirac));
    assert_eq!(set(&buds_2a, "eq", &json!("dirac")), Ok(dirac));
    for key in ["custom", "other", ""] {
        assert!(set(&buds_2a, "eq", &json!(key)).is_err(), "{key}");
    }
    assert_eq!(presets_listed(&buds_2a), 6);
    let plus = ready("nothing-cmf-buds-2-plus");
    let custom = Request::Set(Setting::Preset(Preset::Custom));
    assert_eq!(set(&plus, "eq", &json!("custom")), Ok(custom));
    assert!(set(&plus, "eq", &json!("dirac")).is_err());
    assert_eq!(presets_listed(&plus), 6);
    for product in ["nothing-cmf-buds-pro-2", "nothing-cmf-buds-2"] {
        let both = ready(product);
        assert_eq!(set(&both, "eq", &json!("dirac")), Ok(dirac), "{product}");
        assert_eq!(set(&both, "eq", &json!("custom")), Ok(custom), "{product}");
        assert_eq!(presets_listed(&both), 7, "{product}");
    }
    assert_eq!(dirac.frame(FIRST_FSN), Ok(bytes(captures::BUILT_SET_DIRAC)));
}

#[test]
fn dirac_read_under_either_byte_is_the_one_choice_where_the_model_offers_it() {
    for capture in [captures::BUILT_PRESET_ZERO, captures::BUILT_PRESET_DIRAC] {
        let mut buds = ready("nothing-cmf-buds-2");
        hear(&mut buds, capture);
        let entry = buds.view();
        assert_eq!(entry["eq"]["chosen"], "dirac", "{capture}");
        assert_eq!(presets_listed(&buds), 7, "{capture}");
        assert_eq!(
            entry["eq"]["options"][6],
            json!({"key": "dirac", "name": "Dirac Opteo"})
        );
    }
}

#[test]
fn a_preset_held_outside_the_models_list_is_listed_while_held_and_picking_it_writes_nothing() {
    let held = [
        ("nothing-cmf-buds-2-plus", captures::BUILT_PRESET_DIRAC),
        ("nothing-cmf-buds-2-plus", captures::BUILT_PRESET_ZERO),
        ("nothing-cmf-buds-2a", captures::BUILT_PRESET_CUSTOM),
        ("nothing-cmf-buds-2", captures::BUILT_PRESET_UNKNOWN),
    ];
    for (product, capture) in held {
        let mut buds = ready(product);
        let offered = presets_listed(&buds);
        hear(&mut buds, capture);
        let entry = buds.view();
        let key = entry["eq"]["chosen"].clone();
        assert_eq!(entry["eq"]["options"][offered]["key"], key, "{product}");
        assert_eq!(presets_listed(&buds), offered + 1, "{product}");
        assert!(set(&buds, "eq", &key).is_err(), "{product}");
        assert_eq!(take(&mut buds, "eq", &key), Ok(Taken::Held), "{product}");
        assert!(buds.to_ask().is_empty(), "{product}");
        assert_eq!(buds.wake_at(), None, "{product}");
        assert!(take(&mut buds, "eq", &json!("nonsense")).is_err());
        hear(&mut buds, captures::BUILT_PRESET_CLASSICAL);
        assert_eq!(presets_listed(&buds), offered, "{product}");
        assert!(take(&mut buds, "eq", &key).is_err(), "{product}");
    }
    let mut unknown = ready("nothing-cmf-buds-2");
    hear(&mut unknown, captures::BUILT_PRESET_UNKNOWN);
    let other = json!({"key": "other", "name": "Other"});
    assert_eq!(unknown.view()["eq"]["options"][7], other);
}

#[test]
fn picking_the_held_preset_drops_a_newer_pick_still_waiting_to_go() {
    let mut buds = ready("nothing-cmf-buds-2a");
    hear(&mut buds, captures::BUILT_PRESET_CUSTOM);
    let noise = write(&mut buds, "noise", &json!("off"));
    assert_eq!(take(&mut buds, "eq", &json!("rock")), Ok(Taken::Held));
    assert_eq!(take(&mut buds, "eq", &json!("custom")), Ok(Taken::Held));
    hear_built(&mut buds, 0x700f, noise.fsn, &[]);
    assert_eq!(owed(&buds), [Request::Ask(Query::Noise)]);
}

#[test]
fn a_strength_held_outside_the_models_list_is_picked_without_a_write_only_while_it_is_in_effect() {
    let mut ear1 = ready("nothing-ear-1");
    hear(&mut ear1, captures::BUILT_NOISE_MID);
    let entry = ear1.view();
    assert_eq!(entry["anc_strength"]["chosen"], "mid");
    assert_eq!(
        entry["anc_strength"]["options"][2],
        json!({"key": "mid", "name": "Mid"})
    );
    assert!(set(&ear1, "anc_strength", &json!("mid")).is_err());
    assert_eq!(
        take(&mut ear1, "anc_strength", &json!("mid")),
        Ok(Taken::Held)
    );
    assert!(ear1.to_ask().is_empty());
    assert!(take(&mut ear1, "anc_strength", &json!("adaptive")).is_err());
    hear(&mut ear1, captures::EAR3_NOISE_PUSH_OFF);
    assert_eq!(ear1.view()["anc_strength"]["chosen"], "mid");
    assert!(take(&mut ear1, "anc_strength", &json!("mid")).is_err());
}
