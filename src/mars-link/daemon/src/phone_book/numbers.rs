use std::collections::HashMap;

use super::book::Person;
use crate::phone_numbers::dialed_part;
use crate::phone_numbers::digits;
use crate::phone_numbers::same_number;

const INDEXED_DIGITS: usize = 7;

fn key(number: &str) -> Option<String> {
    let all = digits(dialed_part(number));
    if all.is_empty() {
        return None;
    }
    let start = all.len().saturating_sub(INDEXED_DIGITS);
    Some(all[start..].to_owned())
}

pub(crate) struct NumberIndex<'book> {
    by_key: HashMap<String, Vec<(&'book str, &'book Person)>>,
}

impl<'book> NumberIndex<'book> {
    pub(crate) fn new(people: impl Iterator<Item = &'book Person>) -> Self {
        let mut by_key: HashMap<String, Vec<(&'book str, &'book Person)>> = HashMap::new();
        for person in people {
            for number in &person.numbers {
                if let Some(key) = key(&number.number) {
                    by_key
                        .entry(key)
                        .or_default()
                        .push((number.number.as_str(), person));
                }
            }
        }
        Self { by_key }
    }

    pub(crate) fn find(&self, number: &str) -> Option<&'book Person> {
        self.by_key
            .get(&key(number)?)?
            .iter()
            .find(|(known, _)| same_number(known, number))
            .map(|(_, person)| *person)
    }
}
