use serde_json::{Map, Value};

use super::catalogue::Category;

const HEARING_AID_SERVICES: [&str; 2] = [
    "00001854-0000-1000-8000-00805f9b34fb",
    "0000fdf0-0000-1000-8000-00805f9b34fb",
];

#[must_use]
pub(crate) fn announced(device: &Map<String, Value>, services: &[String]) -> Option<Category> {
    let number = |name: &str| {
        device
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|sent| u32::try_from(sent).ok())
    };
    if services
        .iter()
        .any(|service| HEARING_AID_SERVICES.contains(&service.as_str()))
    {
        return Some(Category::HearingAids);
    }
    number("Appearance")
        .and_then(by_appearance)
        .or_else(|| number("Class").and_then(by_class))
}

#[must_use]
pub(super) fn by_appearance(appearance: u32) -> Option<Category> {
    let (category, subcategory) = (appearance >> 6, appearance & 0x3f);
    match (category, subcategory) {
        (0x01, _) => Some(Category::Phone),
        (0x02, 0x06) | (0x03, _) => Some(Category::Watch),
        (0x02, 0x07) => Some(Category::Tablet),
        (0x02, _) => Some(Category::Computer),
        (0x05 | 0x28, _) => Some(Category::Display),
        (0x08 | 0x09, _) => Some(Category::Tracker),
        (0x0f, 0x01) => Some(Category::Keyboard),
        (0x0f, 0x02) => Some(Category::Mouse),
        (0x0f, 0x03 | 0x04) => Some(Category::Controller),
        (0x0f, 0x05 | 0x07) => Some(Category::Stylus),
        (0x0f, 0x09) => Some(Category::Trackpad),
        (0x21, 0x02) => Some(Category::Soundbar),
        (0x21, 0x05) => Some(Category::Speakerphone),
        (0x21, _) => Some(Category::Speaker),
        (0x23, _) => Some(Category::Car),
        (0x25, 0x01 | 0x05 | 0x06) => Some(Category::Earbuds),
        (0x25, 0x03) => Some(Category::Headphones),
        (0x25, 0x04) => Some(Category::Neckband),
        (0x25, _) => Some(Category::Audio),
        (0x29, _) => Some(Category::HearingAids),
        _ => None,
    }
}

#[must_use]
pub(super) fn by_class(class: u32) -> Option<Category> {
    let (major, minor) = ((class >> 8) & 0x1f, (class >> 2) & 0x3f);
    match (major, minor) {
        (0x01, 0x06) | (0x07, 0x01) => Some(Category::Watch),
        (0x01, 0x07) => Some(Category::Tablet),
        (0x01, _) => Some(Category::Computer),
        (0x02, _) => Some(Category::Phone),
        (0x04, 0x05) => Some(Category::Speaker),
        (0x04, 0x06) => Some(Category::Headphones),
        (0x04, 0x08) => Some(Category::Car),
        (0x04, 0x0c | 0x0d) => Some(Category::Camera),
        (0x04, 0x09 | 0x0b | 0x0e | 0x0f) => Some(Category::Display),
        (0x04, 0x10) => Some(Category::Speakerphone),
        (0x04, 0x12) | (0x08, 0x04) => Some(Category::Controller),
        (0x04, 0x13) => Some(Category::HearingAids),
        (0x04, _) => Some(Category::Audio),
        (0x05, _) => by_peripheral(minor),
        (0x06, _) => by_imaging(class),
        _ => None,
    }
}

fn by_peripheral(minor: u32) -> Option<Category> {
    match (minor >> 4, minor & 0x0f) {
        (0x01 | 0x03, _) => Some(Category::Keyboard),
        (_, 0x01 | 0x02) => Some(Category::Controller),
        (_, 0x05 | 0x07) => Some(Category::Stylus),
        (0x02, _) => Some(Category::Mouse),
        _ => None,
    }
}

fn by_imaging(class: u32) -> Option<Category> {
    const PRINTER: u32 = 1 << 7;
    const CAMERA: u32 = 1 << 5;
    const DISPLAY: u32 = 1 << 4;
    if class & PRINTER != 0 {
        Some(Category::Printer)
    } else if class & CAMERA != 0 {
        Some(Category::Camera)
    } else if class & DISPLAY != 0 {
        Some(Category::Display)
    } else {
        None
    }
}
