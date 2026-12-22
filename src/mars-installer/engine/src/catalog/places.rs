use std::collections::HashMap;

const PLACES: &str = include_str!("../../places/places.tsv");
const COUNTRIES: &str = include_str!("../../places/countries.tsv");
const LINK: &str = "L";

#[derive(Debug, Default)]
pub(super) struct Place<'text> {
    pub(super) codes: Vec<&'text str>,
    pub(super) states: Vec<&'text str>,
    pub(super) partial_states: Vec<&'text str>,
    pub(super) cities: Vec<&'text str>,
}

pub(super) struct Places<'text> {
    most_people_first: HashMap<&'text str, (usize, Place<'text>)>,
    countries: HashMap<&'text str, Vec<&'text str>>,
    former_ids: HashMap<&'text str, Vec<&'text str>>,
}

impl<'text> Places<'text> {
    #[must_use]
    pub(super) fn shipped(zone_links: &'text str) -> Self {
        let most_people_first = rows(PLACES)
            .enumerate()
            .map(|(position, mut columns)| {
                let id = columns.next().unwrap_or_default();
                let mut names = || columns.next().map(listed).unwrap_or_default();
                let place = Place {
                    codes: names(),
                    states: names(),
                    partial_states: names(),
                    cities: names(),
                };
                (id, (position, place))
            })
            .collect();
        let countries = rows(COUNTRIES)
            .filter_map(|mut columns| Some((columns.next()?, listed(columns.next()?))))
            .collect();
        let mut former_ids: HashMap<&str, Vec<&str>> = HashMap::new();
        for line in zone_links.lines() {
            let mut words = line.split_whitespace();
            if words.next() == Some(LINK)
                && let (Some(id), Some(former)) = (words.next(), words.next())
            {
                former_ids.entry(id).or_default().push(former);
            }
        }
        Self {
            most_people_first,
            countries,
            former_ids,
        }
    }

    #[must_use]
    pub(super) fn position(&self, id: &str) -> usize {
        self.most_people_first
            .get(id)
            .map_or(usize::MAX, |(position, _)| *position)
    }

    #[must_use]
    pub(super) fn place(&self, id: &str) -> Option<&Place<'text>> {
        self.most_people_first.get(id).map(|(_, place)| place)
    }

    #[must_use]
    pub(super) fn country(&self, code: &str) -> &[&'text str] {
        self.countries.get(code).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub(super) fn former_ids(&self, id: &str) -> &[&'text str] {
        self.former_ids.get(id).map_or(&[], Vec::as_slice)
    }
}

fn rows(table: &str) -> impl Iterator<Item = std::str::Split<'_, char>> {
    table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t'))
}

fn listed(column: &str) -> Vec<&str> {
    column.split('|').filter(|name| !name.is_empty()).collect()
}
