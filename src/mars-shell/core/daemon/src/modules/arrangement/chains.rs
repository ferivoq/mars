use std::iter;

use super::anchoring::{self, Placed, ShownDevice};
use super::device_places::{Anchor, Beside, DeviceKey, Places};
use super::layout::Layout;

#[must_use]
pub(super) fn resolved(anchor: &Anchor, places: &Places, shown: &[ShownDevice]) -> Option<Anchor> {
    let mut anchor = anchor;
    let mut passed: Vec<&DeviceKey> = Vec::new();
    loop {
        let Beside::Device(key) = &anchor.beside else {
            return Some(anchor.clone());
        };
        let parent = places.get(key)?;
        if shown.iter().any(|device| device.key == *key) {
            return Some(anchor.clone());
        }
        if passed.contains(&key) {
            return None;
        }
        passed.push(key);
        anchor = &parent.anchor;
    }
}

#[must_use]
pub(super) fn with_descendants<'a>(key: &'a DeviceKey, placed: &'a [Placed]) -> Vec<&'a DeviceKey> {
    let mut family = vec![key];
    for device in placed {
        if let Beside::Device(parent) = &device.beside
            && family.contains(&parent)
        {
            family.push(&device.key);
        }
    }
    family
}

fn parent<'a>(device: &Placed, placed: &'a [Placed]) -> Option<&'a Placed> {
    let Beside::Device(key) = &device.beside else {
        return None;
    };
    placed.iter().find(|other| other.key == *key)
}

pub(super) fn ancestors<'a>(
    device: &Placed,
    placed: &'a [Placed],
) -> impl Iterator<Item = &'a Placed> {
    iter::successors(parent(device, placed), |above| parent(above, placed))
}

#[must_use]
pub(super) fn left_behind(
    layout: &Layout,
    moved: &Placed,
    placed: &[Placed],
) -> Vec<(DeviceKey, Anchor)> {
    let mut anchors = Vec::new();
    for child in placed
        .iter()
        .filter(|device| device.beside == Beside::Device(moved.key.clone()))
    {
        let family = with_descendants(&child.key, placed);
        let held_by_family = matches!(&moved.beside, Beside::Device(key) if family.contains(&key));
        let others: Vec<&Placed> = placed
            .iter()
            .filter(|device| device.key != moved.key && !family.contains(&&device.key))
            .chain((!held_by_family).then_some(moved))
            .collect();
        if let Some(anchor) = anchoring::kept_anchor(layout, child.rect, &others) {
            anchors.push((child.key.clone(), anchor));
        }
    }
    anchors
}
