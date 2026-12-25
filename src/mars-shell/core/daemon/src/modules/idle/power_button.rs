use crate::modules::theme::choice::Choice;
use crate::modules::theme::settings_file::IDLE_POWER_BUTTON;

const SLEEP: &str = "sleep";
const MENU: &str = "menu";
const POWER_OFF: &str = "power_off";
const NOTHING: &str = "nothing";
const ON_A_LAPTOP: Choice = Choice {
    key: IDLE_POWER_BUTTON,
    names: &[SLEEP, MENU, POWER_OFF, NOTHING],
    default: SLEEP,
};
const WITHOUT_A_BATTERY: Choice = Choice {
    default: MENU,
    ..ON_A_LAPTOP
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerButton {
    Sleep,
    Menu,
    PowerOff,
    Nothing,
}

impl PowerButton {
    #[must_use]
    pub(super) fn named(name: &str) -> PowerButton {
        match name {
            MENU => PowerButton::Menu,
            POWER_OFF => PowerButton::PowerOff,
            NOTHING => PowerButton::Nothing,
            _ => PowerButton::Sleep,
        }
    }
}

#[must_use]
pub(super) fn choice(has_battery: bool) -> Choice {
    if has_battery {
        ON_A_LAPTOP
    } else {
        WITHOUT_A_BATTERY
    }
}

#[must_use]
pub(super) fn in_effect(saved: Option<&str>, has_battery: bool) -> &'static str {
    choice(has_battery).in_effect(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_it_sleeps_a_laptop_and_opens_the_menu_on_a_desktop() {
        assert_eq!(
            PowerButton::named(in_effect(None, true)),
            PowerButton::Sleep
        );
        assert_eq!(
            PowerButton::named(in_effect(None, false)),
            PowerButton::Menu
        );
    }

    #[test]
    fn a_saved_choice_counts_on_either() {
        for (name, button) in [
            (SLEEP, PowerButton::Sleep),
            (MENU, PowerButton::Menu),
            (POWER_OFF, PowerButton::PowerOff),
            (NOTHING, PowerButton::Nothing),
        ] {
            for has_battery in [true, false] {
                assert_eq!(
                    PowerButton::named(in_effect(Some(name), has_battery)),
                    button
                );
            }
        }
    }
}
