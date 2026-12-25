use serde_json::json;

use super::catalogue::Catalogue;
use super::tests::{INDEX, catalogue, device, fast_pair_advert, objects, product_of, recognised};
use super::*;
use crate::modules::bluetooth::view::Dev;

const ADDRESS: &str = "AA:00:00:00:00:09";

fn art_folder(device: &Dev) -> Option<String> {
    let known = device.product?;
    Some(catalogue().art(known.product, known.colour).folder())
}

fn paired_buds_of(model: &str) -> Option<String> {
    let service = format!("d908aab5-7a90-4cbe-8641-86a553db{model}");
    let paired = json!({"Name": "Alice's Buds", "Paired": true, "UUIDs": [service]});
    let objs = objects(&[("dev_A", device(ADDRESS, &paired))]);
    let read = recognised(&objs, &Remembered::default());
    art_folder(product_of(&read, "dev_A")?.0)
}

#[test]
fn the_model_a_device_sends_picks_its_colours_art() {
    assert_eq!(
        paired_buds_of("0168").as_deref(),
        Some("samsung-galaxy-buds4-pro/white")
    );
}

#[test]
fn a_model_listed_without_a_colour_or_for_another_product_has_the_usual_art() {
    assert_eq!(
        paired_buds_of("0167").as_deref(),
        Some("samsung-galaxy-buds4-pro")
    );
}

#[test]
fn an_advert_without_a_colour_leaves_the_one_remembered_for_the_same_product() {
    let service = "d908aab5-7a90-4cbe-8641-86a553db0167";
    let objs = objects(&[(
        "dev_A",
        device(
            ADDRESS,
            &json!({"Name": "Alice's Buds", "Paired": true, "UUIDs": [service]}),
        ),
    )]);
    let folder_when_remembered_as = |folder: &str| {
        let mut remembered = Remembered::default();
        remembered.remember(ADDRESS, folder);
        let read = recognised(&objs, &remembered);
        art_folder(product_of(&read, "dev_A").expect("recognised").0)
    };
    assert_eq!(
        folder_when_remembered_as("samsung-galaxy-buds4-pro/white").as_deref(),
        Some("samsung-galaxy-buds4-pro/white")
    );
    assert_eq!(
        folder_when_remembered_as("marshall-emberton-ii/cream").as_deref(),
        Some("samsung-galaxy-buds4-pro")
    );
}

#[test]
fn the_classic_twin_takes_the_colour_its_advert_named() {
    let objs = objects(&[
        (
            "dev_A",
            device("AA:00:00:00:00:01", &fast_pair_advert([0x15, 0xAE, 0x46])),
        ),
        (
            "dev_B",
            device(
                ADDRESS,
                &json!({"Name": "Emberton II", "Icon": "audio-card"}),
            ),
        ),
    ]);
    let read = recognised(&objs, &Remembered::default());
    let (twin, _) = product_of(&read, "dev_B").expect("recognised");
    assert_eq!(twin.product.map(|p| p.source), Some(Source::Twin));
    assert_eq!(
        art_folder(twin).as_deref(),
        Some("marshall-emberton-ii/cream")
    );
}

#[test]
fn a_paired_device_keeps_its_colour_and_an_unlisted_one_falls_back_to_the_product() {
    let objs = objects(&[(
        "dev_A",
        device(ADDRESS, &json!({"Name": "Den", "Paired": true})),
    )]);
    let folder_remembered_as = |folder: &str| {
        let mut remembered = Remembered::default();
        remembered.remember(ADDRESS, folder);
        let read = recognised(&objs, &remembered);
        art_folder(product_of(&read, "dev_A").expect("remembered").0)
    };
    assert_eq!(
        folder_remembered_as("marshall-emberton-ii/cream").as_deref(),
        Some("marshall-emberton-ii/cream")
    );
    for plain in ["marshall-emberton-ii/plaid", "marshall-emberton-ii"] {
        assert_eq!(
            folder_remembered_as(plain).as_deref(),
            Some("marshall-emberton-ii")
        );
    }
}

#[test]
fn a_colour_that_cant_be_a_folder_or_has_no_product_is_refused() {
    for bad in [r#"[5, "../white", []]"#, r#"[70, "white", []]"#] {
        let index = INDEX.replace(r#"[5, "white", ["samsung:0x0168"]]"#, bad);
        assert!(Catalogue::parse(index.as_bytes()).is_err(), "{bad}");
    }
}
