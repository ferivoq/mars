use super::*;

fn known(uuids: &[&str], product: &str) -> Option<Features> {
    let uuids: Vec<String> = uuids.iter().map(ToString::to_string).collect();
    Features::known(&uuids, product)
}

#[test]
fn each_vendor_service_gives_its_own_features() {
    for &(service, features) in OWN_SERVICE_MODELS {
        assert_eq!(known(&[service], ""), Some(features), "{service}");
    }
}

#[test]
fn the_vendor_services_tell_the_models_apart() {
    let nc = known(&[LIBERTY_4_NC_SERVICE], "").unwrap();
    assert_eq!(nc.modes, Some(ModeLayout::Liberty4Nc));
    assert_eq!(nc.manual_strengths, 5);
    assert_eq!(nc.switches.len(), 6);
    let pro = known(&[LIBERTY_3_PRO_SERVICE], "").unwrap();
    assert_eq!(pro.modes, Some(ModeLayout::Liberty3Pro));
    assert_eq!(pro.manual_strengths, 3);
    for service in [LIFE_P3_SERVICE, LIFE_NOTE_3_SERVICE] {
        let p3 = known(&[service], "").unwrap();
        assert_eq!(p3.state, Some(StateLayout::LifeP3));
        assert_eq!(p3.modes, None);
    }
    let p40i = known(&[P40I_SERVICE], "").unwrap();
    assert_eq!(p40i.cells, Cells::Pair { case: true });
    assert_eq!(p40i.state, Some(StateLayout::P40i));
    let one = known(&[SPACE_ONE_SERVICE], "").unwrap();
    assert_eq!(one.cells, Cells::Single);
}

#[test]
fn an_upper_case_service_matches() {
    let upper = LIBERTY_4_NC_SERVICE.to_ascii_uppercase();
    assert_eq!(known(&[&upper], ""), Some(LIBERTY_4_NC));
}

#[test]
fn a_vendor_service_wins_over_the_serial_port_and_product() {
    let uuids = [SERIAL_PORT_SERVICE, LIBERTY_3_PRO_SERVICE];
    assert_eq!(known(&uuids, LIFE_Q30_PRODUCT), Some(LIBERTY_3_PRO));
}

#[test]
fn the_serial_port_takes_its_model_from_the_product() {
    let spp = [SERIAL_PORT_SERVICE];
    assert_eq!(known(&spp, LIFE_Q30_PRODUCT), Some(LIFE_Q30));
    assert_eq!(known(&spp, Q20I_PRODUCT), Some(Q20I));
    let pair = known(&spp, LIBERTY_AIR_2_PRO_PRODUCT);
    assert_eq!(pair, Some(LIBERTY_AIR_2_PRO));
}

#[test]
fn every_battery_alone_model_reads_its_own_state_layout() {
    let pair = Cells::Pair { case: false };
    let cased = Cells::Pair { case: true };
    let models = [
        (known(&[P20I_SERVICE], ""), pair, StateLayout::P20i),
        (known(&[P40I_SERVICE], ""), cased, StateLayout::P40i),
        (known(&[SPACE_A40_SERVICE], ""), pair, StateLayout::SpaceA40),
        (
            known(&[SPACE_ONE_SERVICE], ""),
            Cells::Single,
            StateLayout::SpaceOne,
        ),
        (
            known(&[SPACE_Q45_SERVICE], ""),
            Cells::Single,
            StateLayout::SpaceQ45,
        ),
        (
            known(&[SERIAL_PORT_SERVICE], Q20I_PRODUCT),
            Cells::Single,
            StateLayout::Q20i,
        ),
        (
            known(&[SERIAL_PORT_SERVICE], LIBERTY_AIR_2_PRO_PRODUCT),
            pair,
            StateLayout::LibertyAir2Pro,
        ),
    ];
    for (features, cells, layout) in models {
        assert_eq!(features, Some(battery_alone(cells, layout)), "{layout:?}");
    }
}

#[test]
fn no_model_is_left_without_a_state_layout() {
    for (name, features) in OWN_SERVICE_MODELS.iter().chain(SERIAL_PORT_MODELS) {
        assert!(features.state.is_some(), "{name}");
    }
}

#[test]
fn the_life_note_3_has_a_case_as_the_life_p3_has() {
    for service in [LIFE_P3_SERVICE, LIFE_NOTE_3_SERVICE] {
        let features = known(&[service], "").unwrap();
        assert_eq!(features.cells, Cells::Pair { case: true }, "{service}");
    }
}

#[test]
fn a_device_with_no_listed_service_or_product_is_unknown() {
    assert_eq!(known(&[SERIAL_PORT_SERVICE], "anker-soundcore-other"), None);
    assert_eq!(known(&[], LIFE_Q30_PRODUCT), None);
    let unlisted = "0cf12d31-fac3-4553-bd80-d6832e7b9999";
    assert_eq!(known(&[unlisted], LIFE_Q30_PRODUCT), None);
}

#[test]
fn every_registered_service_is_lower_case_and_listed_once() {
    let mut unique = SERVICES.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), SERVICES.len());
    for service in SERVICES {
        assert_eq!(*service, service.to_ascii_lowercase());
    }
}

#[test]
fn every_model_service_is_registered_and_the_serial_port_comes_last() {
    for (service, _) in OWN_SERVICE_MODELS {
        assert!(SERVICES.contains(service), "{service}");
    }
    assert_eq!(SERVICES.last(), Some(&SERIAL_PORT_SERVICE));
}
