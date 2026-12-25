use std::collections::HashMap;

use serde_json::Value;

const LIST_SEPARATOR: char = ',';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Since {
    ByHand,
    KeymapSetAgain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Active {
    address: String,
    keyboard: String,
    keymap: String,
    index: u64,
    locks: (bool, bool),
    in_use: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Switch {
    address: String,
    pub keyboard: String,
    pub index: u64,
}

#[derive(Debug, PartialEq, Eq)]
struct Seen {
    keymap: String,
    index: u64,
}

#[derive(Debug, Default)]
pub(super) struct SharedLayout {
    index_of: HashMap<String, u64>,
    last_seen: HashMap<String, Seen>,
}

impl SharedLayout {
    pub(super) fn switches_after(
        &mut self,
        since: Since,
        devices: &Value,
        is_typed_on: impl Fn(&str) -> bool,
    ) -> Vec<Switch> {
        let mut active = with_several_layouts(devices);
        active.retain(|one| is_typed_on(&one.keyboard));
        let mut together: HashMap<&str, Vec<&Active>> = HashMap::new();
        for one in &active {
            together.entry(&one.keymap).or_default().push(one);
        }
        let mut index_of = HashMap::new();
        let mut switches = Vec::new();
        for (keymap, keyboards) in together {
            let Some(leader) = self.leader(since, &keyboards) else {
                continue;
            };
            let index = if self.was_switched_by_hand(since, leader) {
                leader.index
            } else {
                self.index_of.get(keymap).copied().unwrap_or(leader.index)
            };
            index_of.insert(keymap.to_string(), index);
            switches.extend(
                keyboards
                    .iter()
                    .filter(|one| one.index != index && one.locks == leader.locks)
                    .map(|one| Switch {
                        address: one.address.clone(),
                        keyboard: one.keyboard.clone(),
                        index,
                    }),
            );
        }
        self.index_of = index_of;
        self.last_seen = active
            .into_iter()
            .map(|one| {
                let seen = Seen {
                    keymap: one.keymap,
                    index: one.index,
                };
                (one.address, seen)
            })
            .collect();
        switches
    }

    pub(super) fn switched(&mut self, switch: &Switch) {
        if let Some(seen) = self.last_seen.get_mut(&switch.address) {
            seen.index = switch.index;
        }
    }

    fn leader<'a>(&self, since: Since, keyboards: &[&'a Active]) -> Option<&'a Active> {
        keyboards
            .iter()
            .copied()
            .max_by_key(|one| (self.was_switched_by_hand(since, one), one.in_use))
    }

    fn was_switched_by_hand(&self, since: Since, one: &Active) -> bool {
        since == Since::ByHand
            && self
                .last_seen
                .get(&one.address)
                .is_some_and(|last| last.keymap == one.keymap && last.index != one.index)
    }
}

fn with_several_layouts(devices: &Value) -> Vec<Active> {
    let keyboards = devices["keyboards"].as_array();
    keyboards
        .into_iter()
        .flatten()
        .filter_map(|keyboard| {
            let text = |key: &str| keyboard[key].as_str();
            let layouts = text("layout")?;
            layouts.contains(LIST_SEPARATOR).then_some(())?;
            Some(Active {
                address: text("address")?.to_string(),
                keyboard: text("name")?.to_string(),
                keymap: [layouts, text("variant")?, text("options")?].join(" "),
                index: keyboard["active_layout_index"].as_u64()?,
                locks: (
                    keyboard["capsLock"].as_bool()?,
                    keyboard["numLock"].as_bool()?,
                ),
                in_use: keyboard["main"].as_bool()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    struct Desk {
        shared: SharedLayout,
        keyboards: Vec<Value>,
    }

    impl Desk {
        fn of(keyboards: &[(&str, &str, u64)]) -> Desk {
            let keyboards = keyboards
                .iter()
                .enumerate()
                .map(|(place, (name, layout, index))| {
                    json!({"address": name, "name": name, "layout": layout, "variant": "",
                           "options": "", "active_layout_index": index, "main": place == 0,
                           "capsLock": false, "numLock": false})
                })
                .collect();
            let mut desk = Desk {
                shared: SharedLayout::default(),
                keyboards,
            };
            desk.after(Since::ByHand);
            desk
        }

        fn set(&mut self, name: &str, key: &str, value: Value) {
            let keyboard = self.keyboards.iter_mut().find(|one| one["name"] == name);
            keyboard.unwrap()[key] = value;
        }

        fn switch(&mut self, name: &str, index: u64) {
            self.set(name, "active_layout_index", json!(index));
        }

        fn after(&mut self, since: Since) -> Vec<(String, u64)> {
            let devices = json!({ "keyboards": self.keyboards });
            let is_typed_on = |name: &str| name != "power-button";
            let switches = self.shared.switches_after(since, &devices, is_typed_on);
            for switch in &switches {
                self.switch(&switch.keyboard, switch.index);
                self.shared.switched(switch);
            }
            switches
                .into_iter()
                .map(|switch| (switch.keyboard, switch.index))
                .collect()
        }
    }

    fn switches(keyboard: &str, index: u64) -> [(String, u64); 1] {
        [(keyboard.to_string(), index)]
    }

    #[test]
    fn switching_one_keyboard_switches_the_others() {
        let mut desk = Desk::of(&[("built-in", "us,de", 0), ("desk", "us,de", 0)]);
        assert!(desk.after(Since::ByHand).is_empty());
        desk.switch("desk", 1);
        assert_eq!(desk.after(Since::ByHand), switches("built-in", 1));
        assert!(desk.after(Since::ByHand).is_empty());
    }

    #[test]
    fn a_second_switch_wins_over_the_keyboard_that_followed_the_first() {
        let mut desk = Desk::of(&[("built-in", "us,de", 0), ("desk", "us,de", 0)]);
        desk.switch("desk", 1);
        assert_eq!(desk.after(Since::ByHand), switches("built-in", 1));
        desk.switch("desk", 0);
        assert_eq!(desk.after(Since::ByHand), switches("built-in", 0));
    }

    #[test]
    fn a_button_that_calls_itself_a_keyboard_is_never_switched() {
        let mut desk = Desk::of(&[("built-in", "us,de", 0), ("power-button", "us,de", 0)]);
        desk.switch("built-in", 1);
        assert!(desk.after(Since::ByHand).is_empty());
    }

    #[test]
    fn a_keyboard_with_other_locks_waits_until_they_match() {
        let mut desk = Desk::of(&[("built-in", "us,de", 0), ("desk", "us,de", 0)]);
        desk.set("built-in", "numLock", json!(true));
        desk.switch("built-in", 1);
        assert!(desk.after(Since::ByHand).is_empty());
        desk.set("built-in", "numLock", json!(false));
        assert_eq!(desk.after(Since::ByHand), switches("desk", 1));
    }

    #[test]
    fn a_keyboard_connected_again_takes_the_layout_in_use() {
        let mut desk = Desk::of(&[("built-in", "us,de", 1), ("desk", "us,de", 1)]);
        desk.set("desk", "address", json!("another"));
        desk.switch("desk", 0);
        assert_eq!(desk.after(Since::ByHand), switches("desk", 1));
    }

    #[test]
    fn a_keymap_set_again_keeps_the_layout_in_use() {
        let mut desk = Desk::of(&[("built-in", "us,de", 1), ("desk", "us,de", 1)]);
        desk.switch("built-in", 0);
        desk.switch("desk", 0);
        assert_eq!(desk.after(Since::KeymapSetAgain).len(), 2);
        assert!(desk.after(Since::ByHand).is_empty());
    }

    #[test]
    fn keyboards_with_another_keymap_are_left_alone() {
        let mut desk = Desk::of(&[
            ("built-in", "us,de", 0),
            ("swapped", "us,de", 0),
            ("own", "fr,us", 0),
            ("one", "us", 0),
        ]);
        desk.set("swapped", "options", json!("altwin:swap_lalt_lwin"));
        desk.switch("built-in", 1);
        assert!(desk.after(Since::ByHand).is_empty());
        desk.set("swapped", "options", json!(""));
        assert_eq!(desk.after(Since::ByHand), switches("swapped", 1));
    }
}
