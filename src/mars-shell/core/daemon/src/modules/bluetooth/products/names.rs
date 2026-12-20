use std::collections::HashMap;

use super::catalogue::{Catalogue, ProductIndex};

const SHORTEST_KEY: usize = 6;
const MOST_NAMES_KEPT: usize = 256;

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
    let mut longest: Option<(usize, &[ProductIndex])> = None;
    let mut tied = false;
    for (key, products) in catalogue.name_keys() {
        if key.len() < SHORTEST_KEY || !device_name.contains(key) {
            continue;
        }
        match longest {
            Some((length, _)) if key.len() < length => {}
            Some((length, held)) if key.len() == length => tied |= held != products,
            _ => {
                longest = Some((key.len(), products));
                tied = false;
            }
        }
    }
    match longest {
        Some((_, [only])) if !tied => Some(*only),
        _ => None,
    }
}
