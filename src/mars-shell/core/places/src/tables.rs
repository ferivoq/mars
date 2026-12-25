use std::collections::HashMap;

const CITIES: &str = include_str!("../tables/cities.tsv");
const STATES: &str = include_str!("../tables/states.tsv");
const ZONES: &str = include_str!("../tables/zones.tsv");
const COUNTRIES: &str = include_str!("../tables/countries.tsv");
const LINK: &str = "L";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct City {
    pub names: &'static str,
    pub state_code: &'static str,
    pub state: &'static str,
    pub zone: &'static str,
    pub latitude: f32,
    pub longitude: f32,
}

impl City {
    #[must_use]
    pub fn name(&self) -> &'static str {
        listed(self.names).next().unwrap_or(self.names)
    }

    pub fn all_names(&self) -> impl Iterator<Item = &'static str> + use<> {
        listed(self.names)
    }

    #[must_use]
    pub fn country_code(&self) -> &'static str {
        self.state_code
            .split_once('.')
            .map_or(self.state_code, |(country, _)| country)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Zone {
    pub id: &'static str,
    pub codes: Vec<&'static str>,
    pub states: Vec<&'static str>,
    pub partial_states: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Country {
    pub code: &'static str,
    pub names: Vec<&'static str>,
    pub languages: Vec<&'static str>,
}

struct State {
    name: &'static str,
    zones: Vec<usize>,
}

pub struct Tables {
    pub cities: Vec<City>,
    pub zones: Vec<Zone>,
    countries: HashMap<&'static str, Country>,
}

impl Tables {
    #[must_use]
    pub fn read() -> Tables {
        let mut zones: Vec<Zone> = rows(ZONES)
            .map(|mut columns| Zone {
                id: next(&mut columns),
                codes: listed(next(&mut columns)).collect(),
                ..Zone::default()
            })
            .collect();
        let states: HashMap<&str, State> = rows(STATES)
            .map(|mut columns| {
                let code = next(&mut columns);
                let name = next(&mut columns);
                let there: Vec<usize> = listed(next(&mut columns)).filter_map(row).collect();
                for (rank, zone) in there.iter().enumerate() {
                    let zone = &mut zones[*zone];
                    if rank == 0 {
                        zone.states.push(name);
                    } else {
                        zone.partial_states.push(name);
                    }
                }
                (code, State { name, zones: there })
            })
            .collect();
        let cities = rows(CITIES)
            .filter_map(|mut columns| {
                let names = next(&mut columns);
                let state_code = next(&mut columns);
                let latitude = next(&mut columns).parse().ok()?;
                let longitude = next(&mut columns).parse().ok()?;
                let state = states.get(state_code);
                let zone = row(next(&mut columns))
                    .or_else(|| state.and_then(|state| state.zones.first().copied()))?;
                Some(City {
                    names,
                    state_code,
                    state: state.map_or("", |state| state.name),
                    zone: zones[zone].id,
                    latitude,
                    longitude,
                })
            })
            .collect();
        let countries = rows(COUNTRIES)
            .map(|mut columns| {
                let code = next(&mut columns);
                let country = Country {
                    code,
                    names: listed(next(&mut columns)).collect(),
                    languages: listed(next(&mut columns)).collect(),
                };
                (code, country)
            })
            .collect();
        Tables {
            cities,
            zones,
            countries,
        }
    }

    #[must_use]
    pub fn country(&self, code: &str) -> Option<&Country> {
        self.countries.get(code)
    }

    #[must_use]
    pub fn country_name(&self, code: &str) -> &'static str {
        self.country(code)
            .and_then(|country| country.names.first().copied())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn cities_by_country(&self) -> HashMap<&'static str, usize> {
        let mut cities = HashMap::new();
        for city in &self.cities {
            *cities.entry(city.country_code()).or_default() += 1;
        }
        cities
    }

    pub fn countries(&self) -> impl Iterator<Item = &Country> {
        self.countries.values()
    }
}

#[must_use]
pub fn former_ids(zone_links: &str) -> HashMap<&str, Vec<&str>> {
    let mut former_ids: HashMap<&str, Vec<&str>> = HashMap::new();
    for line in zone_links.lines() {
        let mut words = line.split_whitespace();
        if words.next() == Some(LINK)
            && let (Some(id), Some(former)) = (words.next(), words.next())
        {
            former_ids.entry(id).or_default().push(former);
        }
    }
    former_ids
}

fn rows(table: &'static str) -> impl Iterator<Item = std::str::Split<'static, char>> {
    table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t'))
}

fn next(columns: &mut impl Iterator<Item = &'static str>) -> &'static str {
    columns.next().unwrap_or_default()
}

fn listed(column: &'static str) -> impl Iterator<Item = &'static str> {
    column.split('|').filter(|name| !name.is_empty())
}

fn row(column: &str) -> Option<usize> {
    column.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_of_the_tables_is_read() {
        let tables = Tables::read();
        assert_eq!(tables.cities.len(), rows(CITIES).count());
        assert!(tables.cities.iter().all(|city| {
            city.latitude.abs() <= 90.0
                && city.longitude.abs() <= 180.0
                && tables.country(city.country_code()).is_some()
        }));
        assert!(tables.zones.iter().all(|zone| !zone.id.is_empty()));
    }

    #[test]
    fn a_city_has_its_state_country_and_zone() {
        let tables = Tables::read();
        let city = |name: &str| {
            *tables
                .cities
                .iter()
                .find(|city| city.name() == name)
                .unwrap()
        };
        let mumbai = city("Mumbai");
        assert_eq!(
            (mumbai.state, mumbai.zone, mumbai.country_code()),
            ("Maharashtra", "Asia/Kolkata", "IN")
        );
        assert!(mumbai.all_names().any(|name| name == "Bombay"));
        assert_eq!(city("Hong Kong").zone, "Asia/Hong_Kong");
        assert_eq!(tables.country_name("IN"), "India");
    }

    #[test]
    fn a_state_is_mostly_in_its_first_zone() {
        let tables = Tables::read();
        let zone = |id: &str| tables.zones.iter().find(|zone| zone.id == id).unwrap();
        assert!(zone("America/Chicago").states.contains(&"Texas"));
        assert!(zone("America/Denver").partial_states.contains(&"Texas"));
        assert!(zone("America/New_York").codes.contains(&"ET"));
    }

    #[test]
    fn links_give_a_zones_former_ids() {
        let former =
            former_ids("Z Asia/Kolkata 5:53:28 - LMT 1854\nL Asia/Kolkata Asia/Calcutta\n");
        assert_eq!(former["Asia/Kolkata"], ["Asia/Calcutta"]);
    }
}
