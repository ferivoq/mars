use super::catalogue::Category;
use super::worded::worded;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Sound,
    Input,
    Personal,
    Worn,
    Office,
    Unknown,
}

#[must_use]
pub(crate) fn likely(name: Option<&str>, announced: Option<Category>) -> Option<Category> {
    let named = name.and_then(worded);
    match (announced, named) {
        (Some(announced), Some(named)) if family(announced) != family(named) => Some(announced),
        (announced, named) => named.or(announced),
    }
}

fn family(category: Category) -> Family {
    match category {
        Category::Earbuds
        | Category::Headphones
        | Category::Neckband
        | Category::OpenEar
        | Category::Headset
        | Category::HearingAids
        | Category::Speaker
        | Category::Soundbar
        | Category::Speakerphone
        | Category::Car
        | Category::Audio => Family::Sound,
        Category::Controller
        | Category::Keyboard
        | Category::Mouse
        | Category::Trackpad
        | Category::Stylus => Family::Input,
        Category::Watch | Category::Phone | Category::Tablet | Category::Computer => {
            Family::Personal
        }
        Category::Band | Category::Ring | Category::Tracker => Family::Worn,
        Category::Display | Category::Printer | Category::Camera => Family::Office,
        Category::Other => Family::Unknown,
    }
}
