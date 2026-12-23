use std::collections::HashMap;

use super::catalogue::{Catalogue, ProductIndex};

const SHORTEST_KEY: usize = 6;
const SHORTEST_WHOLE_NAME: usize = 4;
const MOST_NAMES_KEPT: usize = 256;
const OTHER_MODEL_WORDS: [&str; 8] = [
    "pro", "max", "plus", "ultra", "lite", "mini", "active", "classic",
];

#[must_use]
pub(crate) fn normalised(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[derive(Default)]
pub(crate) struct NameMatches(HashMap<String, Option<ProductIndex>>);

impl NameMatches {
    pub(crate) fn product_named(
        &mut self,
        catalogue: &Catalogue,
        device_name: &str,
    ) -> Option<ProductIndex> {
        if self.0.len() >= MOST_NAMES_KEPT && !self.0.contains_key(device_name) {
            self.0.clear();
        }
        *self
            .0
            .entry(device_name.to_string())
            .or_insert_with(|| longest_named(catalogue, &normalised(device_name)))
    }
}

fn longest_named(catalogue: &Catalogue, device_name: &str) -> Option<ProductIndex> {
    let mut longest: Option<(usize, &[ProductIndex], &str)> = None;
    let mut tied = false;
    for (key, products) in catalogue.name_keys() {
        let Some(at) = device_name.find(key) else {
            continue;
        };
        let shortest = if key == device_name {
            SHORTEST_WHOLE_NAME
        } else {
            SHORTEST_KEY
        };
        if key.len() < shortest {
            continue;
        }
        match longest {
            Some((length, ..)) if key.len() < length => {}
            Some((length, held, _)) if key.len() == length => tied |= held != products,
            _ => {
                longest = Some((key.len(), products, &device_name[at + key.len()..]));
                tied = false;
            }
        }
    }
    match longest {
        Some((_, [only], rest)) if !tied && !names_another_model(rest) => Some(*only),
        _ => None,
    }
}

fn names_another_model(rest: &str) -> bool {
    OTHER_MODEL_WORDS.iter().any(|word| rest.starts_with(word))
}
