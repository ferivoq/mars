use super::devices::AttachedKeyboard;

const SEPARATOR: char = ',';
const UNSAFE_IN_SETTINGS: [char; 2] = ['"', '\\'];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Swapped {
    names: Vec<String>,
}

impl Swapped {
    #[must_use]
    pub(super) fn stored(text: Option<&str>) -> Swapped {
        let names = text.unwrap_or_default().split(SEPARATOR);
        Swapped {
            names: names
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    #[must_use]
    pub(super) fn has(&self, keyboard: &AttachedKeyboard) -> bool {
        keyboard
            .hyprland_names
            .iter()
            .any(|name| self.names.contains(name))
    }

    pub(super) fn set(&mut self, keyboard: &AttachedKeyboard, on: bool) {
        self.names
            .retain(|name| !keyboard.hyprland_names.contains(name));
        if on {
            self.names.extend(keyboard.hyprland_names.iter().cloned());
        }
    }

    #[must_use]
    pub(super) fn text(&self) -> String {
        self.names.join(&SEPARATOR.to_string())
    }
}

#[must_use]
pub(super) fn offered(keyboard: &AttachedKeyboard) -> bool {
    (keyboard.external || keyboard.from_apple)
        && keyboard
            .hyprland_names
            .iter()
            .all(|name| !name.is_empty() && !name.contains(UNSAFE_IN_SETTINGS))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyboard(names: &[&str]) -> AttachedKeyboard {
        AttachedKeyboard {
            name: "Acme".into(),
            hyprland_names: names.iter().map(ToString::to_string).collect(),
            external: true,
            from_apple: false,
            claims_number_pad: false,
        }
    }

    #[test]
    fn a_keyboard_is_swapped_by_all_its_names_and_the_absent_ones_stay() {
        let acme = keyboard(&["acme", "acme-keyboard"]);
        let mut swapped = Swapped::stored(Some("away"));
        swapped.set(&acme, true);
        swapped.set(&acme, true);
        assert_eq!(swapped.text(), "away,acme,acme-keyboard");
        assert!(swapped.has(&acme));
        swapped.set(&acme, false);
        assert_eq!(swapped.text(), "away");
        assert_eq!(Swapped::stored(None).text(), "");
    }

    #[test]
    fn built_in_keyboards_and_names_the_settings_cannot_hold_are_not_offered() {
        assert!(offered(&keyboard(&["acme"])));
        assert!(!offered(&keyboard(&["acme \"mini\""])));
        let mut built_in = keyboard(&["at-translated-set-2-keyboard"]);
        built_in.external = false;
        assert!(!offered(&built_in));
        built_in.from_apple = true;
        assert!(offered(&built_in));
    }
}
