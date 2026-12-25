use serde_json::Value;
use serde_json::json;

const OTHER_KEY: &str = "other";
const OTHER_NAME: &str = "Other";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<W> {
    pub wire: W,
    pub key: &'static str,
    pub name: &'static str,
}

impl<W: Copy + PartialEq> Choice<W> {
    #[must_use]
    pub const fn new(wire: W, key: &'static str, name: &'static str) -> Self {
        Choice { wire, key, name }
    }

    #[must_use]
    pub fn option(&self) -> Value {
        option(self.key, self.name)
    }

    #[must_use]
    pub fn held(&self) -> Held<'static> {
        Held::Named {
            key: self.key,
            name: self.name,
        }
    }
}

#[must_use]
pub fn by_wire<W: Copy + PartialEq>(choices: &[Choice<W>], wire: W) -> Option<Choice<W>> {
    choices.iter().copied().find(|choice| choice.wire == wire)
}

#[must_use]
pub fn by_key<W: Copy + PartialEq>(choices: &[Choice<W>], key: &str) -> Option<Choice<W>> {
    choices.iter().copied().find(|choice| choice.key == key)
}

#[must_use]
pub fn keys<'a>(keys: impl IntoIterator<Item = &'a str>) -> String {
    keys.into_iter().collect::<Vec<_>>().join(", ")
}

#[must_use]
pub fn option(key: &str, name: &str) -> Value {
    json!({"key": key, "name": name})
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held<'a> {
    Unreported,
    Named { key: &'a str, name: &'a str },
    Unnamed,
}

#[must_use]
pub fn view<'a>(offered: impl IntoIterator<Item = (&'a str, &'a str)>, held: Held<'a>) -> Value {
    let offered: Vec<(&str, &str)> = offered.into_iter().collect();
    let mut options: Vec<Value> = offered
        .iter()
        .map(|&(key, name)| option(key, name))
        .collect();
    let chosen = match held {
        Held::Unreported => None,
        Held::Named { key, .. } if offered.iter().any(|&(offered, _)| offered == key) => Some(key),
        Held::Named { key, name } => {
            options.push(option(key, name));
            Some(key)
        }
        Held::Unnamed => {
            options.push(option(OTHER_KEY, OTHER_NAME));
            Some(OTHER_KEY)
        }
    };
    json!({"chosen": chosen, "options": options})
}

#[must_use]
pub fn table_view<W: Copy + PartialEq>(
    table: &[Choice<W>],
    offered: impl Fn(&Choice<W>) -> bool,
    held: Option<W>,
    unnamed: Held<'static>,
) -> Value {
    let held = match held {
        None => Held::Unreported,
        Some(wire) => by_wire(table, wire).map_or(unnamed, |choice| choice.held()),
    };
    let offered = table.iter().filter(|choice| offered(choice));
    view(offered.map(|choice| (choice.key, choice.name)), held)
}

#[cfg(test)]
mod tests;
