use super::anchoring::{Placed, dropped, placed};
use super::anchoring_tests::{
    LANDSCAPE, PHONE, at, beside_thing, key, on_device, on_screen, panel_over_monitor,
    phone_tablet_laptop, rect_of, shown,
};
use super::chains::left_behind;
use super::device_places::{DeviceKey, Places, Side};
use super::geometry::Point;
use super::layout::Layout;

fn tablet_dropped_at(layout: &Layout, places: &Places, at_point: Point) -> (Placed, Vec<Placed>) {
    let devices = [shown("tablet", LANDSCAPE), shown("phone", PHONE)];
    let chain = placed(layout, &devices, places, &[]);
    let tablet = chain
        .iter()
        .find(|device| device.key == key("tablet"))
        .unwrap();
    let others: Vec<&Placed> = chain
        .iter()
        .filter(|device| device.key != tablet.key)
        .collect();
    let (rect, anchor) = dropped(layout, LANDSCAPE, at_point, &others).unwrap();
    let moved = Placed {
        rect,
        beside: anchor.beside,
        ..tablet.clone()
    };
    (moved, chain)
}

fn after_the_drop(layout: &Layout, places: &Places, moved: &Placed, chain: &[Placed]) -> Places {
    let mut places = places.clone();
    for (child, anchor) in left_behind(layout, moved, chain) {
        places.get_mut(&child).unwrap().anchor = anchor;
    }
    places
}

fn phone_under_the_tablet() -> Places {
    let mut places = phone_tablet_laptop();
    places.get_mut(&key("phone")).unwrap().anchor =
        beside_thing(on_device("tablet"), Side::Bottom, 1400 - 412).anchor;
    places
}

#[test]
fn a_child_touching_a_screen_stays_exactly_where_it_was_when_its_parent_moves() {
    let layout = panel_over_monitor();
    let places = phone_under_the_tablet();
    let (moved, chain) = tablet_dropped_at(&layout, &places, Point { x: 1800, y: 100 });
    assert_eq!(rect_of(&chain, "phone"), at(-412, 976, PHONE));

    let places = after_the_drop(&layout, &places, &moved, &chain);
    let phone = &places.get(&key("phone")).unwrap().anchor;
    assert_eq!(phone.beside, on_screen("monitor"));
    assert_eq!((phone.side, phone.along), (Side::Left, 976 - 1125));
}

#[test]
fn a_child_left_touching_nothing_settles_on_the_nearest_thing_not_its_old_parent() {
    let layout = panel_over_monitor();
    let places = phone_tablet_laptop();
    let (moved, chain) = tablet_dropped_at(&layout, &places, Point { x: 1800, y: 100 });
    let places = after_the_drop(&layout, &places, &moved, &chain);
    let phone = &places.get(&key("phone")).unwrap().anchor;
    assert_eq!(phone.beside, on_screen("panel"));
    assert_eq!(phone.side, Side::Left);
}

#[test]
fn a_parent_dropped_against_its_child_never_makes_a_loop() {
    let layout = panel_over_monitor();
    let places = phone_tablet_laptop();
    let beyond_the_phone = Point {
        x: -1400 - 412 - 1400,
        y: 100,
    };
    let (moved, chain) = tablet_dropped_at(&layout, &places, beyond_the_phone);
    assert_eq!(moved.beside, on_device("phone"));
    let places = after_the_drop(&layout, &places, &moved, &chain);
    let phone: &DeviceKey = &key("phone");
    assert_ne!(
        places.get(phone).unwrap().anchor.beside,
        on_device("tablet")
    );
}
