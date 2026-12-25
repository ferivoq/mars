use mars_places::Closeness;
use mars_places::closest;
use serde::Deserialize;
use serde::Serialize;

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

impl ZoneNames {
    #[must_use]
    pub fn rank(&self, plain_query: &str) -> Option<ZoneRank> {
        if plain_query.is_empty() {
            return None;
        }
        closest(&self.countries, plain_query)
            .map(ZoneRank::Country)
            .or_else(|| {
                self.codes
                    .iter()
                    .any(|code| code == plain_query)
                    .then_some(ZoneRank::Code)
            })
            .or_else(|| closest(&self.states, plain_query).map(ZoneRank::State))
            .or_else(|| closest(&self.partial_states, plain_query).map(ZoneRank::PartialState))
            .or_else(|| closest(&self.cities, plain_query).map(ZoneRank::City))
    }
}

#[cfg(test)]
mod tests {
    use mars_places::plain_name;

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
}
