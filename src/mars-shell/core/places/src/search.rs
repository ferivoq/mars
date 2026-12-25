use std::collections::HashMap;
use std::collections::HashSet;

use crate::City;
use crate::Closeness;
use crate::Tables;
use crate::closeness;
use crate::closest;
use crate::plain_name;

const SAME_SPOT_DEGREES: f32 = 2.0;
const FULL_TURN_DEGREES: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    Country,
    Code,
    City,
    State,
    CityStart,
    CountryStart,
    StateStart,
    LaterWord,
    EveryWord,
}

struct Query {
    phrase: String,
}

impl Tables {
    #[must_use]
    pub fn cities_named(&self, query: &str) -> Vec<&City> {
        let query = Query {
            phrase: plain_name(query),
        };
        if query.phrase.is_empty() {
            return Vec::new();
        }
        let countries: HashMap<&str, Vec<String>> = self
            .countries()
            .map(|country| (country.code, plain_names(country.names.iter().copied())))
            .collect();
        let zones_by_code: HashSet<&str> = self
            .zones
            .iter()
            .filter(|zone| {
                zone.codes
                    .iter()
                    .any(|code| plain_name(code) == query.phrase)
            })
            .map(|zone| zone.id)
            .collect();
        let no_names = Vec::new();
        let mut found: Vec<(Found, &City)> = self
            .cities
            .iter()
            .filter_map(|city| {
                let country = countries.get(city.country_code()).unwrap_or(&no_names);
                let by_code = zones_by_code.contains(city.zone);
                Some((query.finds(city, country, by_code)?, city))
            })
            .collect();
        found.sort_by_key(|(how, _)| *how);
        found.into_iter().map(|(_, city)| city).collect()
    }

    #[must_use]
    pub fn city_near(&self, latitude: f32, longitude: f32) -> Option<&City> {
        let away = |city: &City| {
            let across = (city.longitude - longitude).abs();
            let across = across.min(FULL_TURN_DEGREES - across);
            across.hypot(city.latitude - latitude)
        };
        let nearest = self
            .cities
            .iter()
            .min_by(|one, other| away(one).total_cmp(&away(other)))?;
        self.cities
            .iter()
            .find(|city| city.zone == nearest.zone && away(city) <= SAME_SPOT_DEGREES)
            .or(Some(nearest))
    }

    #[must_use]
    pub fn biggest_of_each_country(&self) -> Vec<&City> {
        let mut countries = HashSet::new();
        self.cities
            .iter()
            .filter(|city| countries.insert(city.country_code()))
            .collect()
    }

    #[must_use]
    pub fn city_of_zone(&self, id: &str) -> Option<&City> {
        let called = plain_name(id.rsplit('/').next().unwrap_or(id));
        let in_zone = || self.cities.iter().filter(|city| city.zone == id);
        let as_called = |wanted: Closeness| {
            in_zone().find(|city| {
                closest(&plain_names(city.all_names()), &called)
                    .is_some_and(|closeness| closeness <= wanted)
            })
        };
        as_called(Closeness::Whole)
            .or_else(|| as_called(Closeness::Start))
            .or_else(|| in_zone().next())
    }
}

impl Query {
    fn finds(&self, city: &City, country: &[String], by_code: bool) -> Option<Found> {
        let names = plain_names(city.all_names());
        let state = plain_name(city.state);
        let by_city = closest(&names, &self.phrase).map(|closeness| match closeness {
            Closeness::Whole => Found::City,
            Closeness::Start => Found::CityStart,
            Closeness::LaterWord => Found::LaterWord,
        });
        let by_country = closest(country, &self.phrase).map(|closeness| match closeness {
            Closeness::Whole => Found::Country,
            Closeness::Start => Found::CountryStart,
            Closeness::LaterWord => Found::LaterWord,
        });
        let by_state = closeness(&state, &self.phrase).map(|closeness| match closeness {
            Closeness::Whole => Found::State,
            Closeness::Start => Found::StateStart,
            Closeness::LaterWord => Found::LaterWord,
        });
        let by_every_word = || {
            let anywhere = |word: &str| {
                closest(names.iter().chain(country), word)
                    .or_else(|| closeness(&state, word))
                    .is_some()
            };
            self.phrase
                .split(' ')
                .all(anywhere)
                .then_some(Found::EveryWord)
        };
        [
            by_country,
            by_code.then_some(Found::Code),
            by_city,
            by_state,
        ]
        .into_iter()
        .flatten()
        .min()
        .or_else(by_every_word)
    }
}

fn plain_names(names: impl IntoIterator<Item = &'static str>) -> Vec<String> {
    names.into_iter().map(plain_name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(query: &str) -> &'static str {
        Tables::read()
            .cities_named(query)
            .first()
            .map_or("", |city| city.name())
    }

    #[test]
    fn a_city_is_found_by_its_name_a_former_name_and_without_its_accents() {
        assert_eq!(first("Nashik"), "Nashik");
        assert_eq!(first("bombay"), "Mumbai");
        assert_eq!(first("sao paulo"), "São Paulo");
        assert_eq!(first("São P"), "São Paulo");
        assert_eq!(first("nowhere at all"), "");
        assert_eq!(first("  "), "");
    }

    #[test]
    fn a_country_or_state_lists_its_cities_with_the_most_people_first() {
        let tables = Tables::read();
        let india = tables.cities_named("india");
        assert_eq!(india[0].name(), "Mumbai");
        assert!(india[..100].iter().all(|city| city.country_code() == "IN"));
        assert!(
            tables.cities_named("texas")[..10]
                .iter()
                .all(|city| city.state == "Texas")
        );
    }

    #[test]
    fn a_clock_code_finds_its_zone() {
        assert_eq!(first("IST"), "Mumbai");
        assert_eq!(first("NPT"), "Kathmandu");
    }

    #[test]
    fn words_from_a_city_and_its_state_or_country_find_it_together() {
        assert_eq!(first("Paris, France"), "Paris");
        let state = |query: &str| Tables::read().cities_named(query)[0].state;
        assert_eq!(state("springfield missouri"), "Missouri");
        assert_eq!(state("springfield massachusetts"), "Massachusetts");
    }

    #[test]
    fn a_spot_on_the_map_is_the_biggest_city_close_by_or_else_the_nearest() {
        let tables = Tables::read();
        let near = |latitude, longitude| tables.city_near(latitude, longitude).unwrap().name();
        assert_eq!(near(19.5, 73.5), "Mumbai");
        assert_eq!(
            tables.city_near(-48.0, -170.0).unwrap().country_code(),
            "NZ"
        );
        assert_eq!(
            tables.city_near(-18.0, -179.9).unwrap().country_code(),
            "FJ"
        );
    }

    #[test]
    fn a_spot_by_a_border_stays_in_the_zone_of_its_nearest_city() {
        let tables = Tables::read();
        let zone = |latitude, longitude| tables.city_near(latitude, longitude).unwrap().zone;
        assert_eq!(zone(36.72, -4.42), "Europe/Madrid");
        assert_eq!(zone(31.77, 35.21), "Asia/Jerusalem");
        assert_eq!(zone(31.63, 74.87), "Asia/Kolkata");
        assert_eq!(zone(52.37, 4.9), "Europe/Amsterdam");
        assert_eq!(zone(32.53, -117.02), "America/Tijuana");
        assert_eq!(zone(32.72, -117.16), "America/Los_Angeles");
    }

    #[test]
    fn a_spot_in_open_sea_is_the_nearest_city_however_far() {
        let tables = Tables::read();
        let country = |latitude, longitude| {
            let city = tables.city_near(latitude, longitude);
            city.unwrap().country_code()
        };
        assert_eq!(country(36.0, -30.0), "PT");
        assert_eq!(country(-20.0, 75.0), "MU");
    }

    #[test]
    fn a_zone_is_its_namesake_city_or_else_its_biggest() {
        let tables = Tables::read();
        let named = |zone: &str| tables.city_of_zone(zone).map(City::name);
        assert_eq!(named("Asia/Kolkata"), Some("Kolkata"));
        assert_eq!(named("America/New_York"), Some("New York City"));
        assert_eq!(named("Europe/Kyiv"), Some("Kyiv"));
        assert_eq!(named("Etc/UTC"), None);
    }
}
