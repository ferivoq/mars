use serde::Deserialize;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneNames {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub countries: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub partial_states: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZoneRank {
    Country(Closeness),
    Code,
    State(Closeness),
    PartialState(Closeness),
    City(Closeness),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closeness {
    Whole,
    Start,
    LaterWord,
}

impl ZoneNames {
    #[must_use]
    pub fn rank(&self, plain_query: &str) -> Option<ZoneRank> {
        if plain_query.is_empty() {
            return None;
        }
        let closest = |names: &[String]| {
            names
                .iter()
                .filter_map(|name| closeness(name, plain_query))
                .min()
        };
        closest(&self.countries)
            .map(ZoneRank::Country)
            .or_else(|| {
                self.codes
                    .iter()
                    .any(|code| code == plain_query)
                    .then_some(ZoneRank::Code)
            })
            .or_else(|| closest(&self.states).map(ZoneRank::State))
            .or_else(|| closest(&self.partial_states).map(ZoneRank::PartialState))
            .or_else(|| closest(&self.cities).map(ZoneRank::City))
    }
}

fn closeness(name: &str, query: &str) -> Option<Closeness> {
    if let Some(rest) = name.strip_prefix(query) {
        return Some(if rest.is_empty() {
            Closeness::Whole
        } else {
            Closeness::Start
        });
    }
    name.match_indices(' ')
        .any(|(space, _)| name[space + 1..].starts_with(query))
        .then_some(Closeness::LaterWord)
}

#[must_use]
pub fn plain_name(name: &str) -> String {
    let letters: String = name
        .nfkd()
        .filter(|letter| !is_combining_mark(*letter) && !matches!(letter, '\'' | '’' | '.'))
        .map(|letter| {
            if letter.is_alphanumeric() {
                letter
            } else {
                ' '
            }
        })
        .flat_map(char::to_lowercase)
        .collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|name| plain_name(name)).collect()
    }

    fn india() -> ZoneNames {
        ZoneNames {
            countries: names(&["India"]),
            codes: names(&["IST"]),
            states: names(&["Maharashtra", "West Bengal"]),
            partial_states: Vec::new(),
            cities: names(&["Kolkata", "Calcutta", "Mumbai"]),
        }
    }

    #[test]
    fn a_country_comes_before_a_state_and_a_state_before_a_city() {
        let indiana = ZoneNames {
            states: names(&["Indiana"]),
            cities: names(&["Indianapolis"]),
            ..ZoneNames::default()
        };
        assert_eq!(
            india().rank("india"),
            Some(ZoneRank::Country(Closeness::Whole))
        );
        assert_eq!(
            indiana.rank("india"),
            Some(ZoneRank::State(Closeness::Start))
        );
        assert_eq!(
            indiana.rank("indianap"),
            Some(ZoneRank::City(Closeness::Start))
        );
        assert!(india().rank("india") < indiana.rank("india"));
    }

    #[test]
    fn every_kind_of_name_finds_the_zone_and_a_code_only_whole() {
        assert_eq!(india().rank("ist"), Some(ZoneRank::Code));
        assert_eq!(india().rank("is"), None);
        assert_eq!(
            india().rank("bengal"),
            Some(ZoneRank::State(Closeness::LaterWord))
        );
        assert_eq!(
            india().rank("calcutta"),
            Some(ZoneRank::City(Closeness::Whole))
        );
        assert_eq!(india().rank("olkata"), None);
        assert_eq!(india().rank(""), None);
    }

    #[test]
    fn plain_names_drop_accents_case_and_punctuation() {
        assert_eq!(plain_name("São Paulo"), "sao paulo");
        assert_eq!(plain_name("St. John's"), "st johns");
        assert_eq!(
            plain_name("America/Port-au-Prince"),
            "america port au prince"
        );
    }
}
