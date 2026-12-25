use std::collections::HashMap;
use std::fs;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use mars_places::City;
use mars_places::Tables;
use mars_places::plain_name;
use serde_json::Value;
use serde_json::json;

use crate::util::system_root;

const MOST_SHOWN: usize = 60;
const ZONE_LINKS: &str = "usr/share/zoneinfo/tzdata.zi";
pub(super) const UTC: &str = "UTC";
const UTC_NAMES: [&str; 4] = ["utc", "gmt", "zulu", "coordinated universal time"];
const UTC_IN_FULL: &str = "Coordinated Universal Time";
const SECONDS_PER_MINUTE: i32 = 60;
const MINUTES_PER_HOUR: i32 = 60;
const FARTHEST_HOURS_FROM_UTC: i32 = 14;

pub(super) struct Home<'home> {
    pub zone: &'home str,
    pub city: Option<&'home City>,
    pub now: Timestamp,
}

#[must_use]
pub(super) fn id_of(city: &City) -> String {
    format!("{} {}", city.state_code, city.name())
}

#[must_use]
pub(super) fn city_called<'tables>(tables: &'tables Tables, id: &str) -> Option<&'tables City> {
    let (state_code, name) = id.split_once(' ')?;
    tables
        .cities
        .iter()
        .find(|city| city.state_code == state_code && city.name() == name)
}

pub(super) struct Places {
    pub tables: Tables,
    renamed_zones: HashMap<String, String>,
}

impl Places {
    #[must_use]
    pub(super) fn read() -> Places {
        let links = fs::read_to_string(system_root().join(ZONE_LINKS)).unwrap_or_default();
        let mut renamed_zones = HashMap::new();
        for (current, former_ids) in mars_places::former_ids(&links) {
            for former in former_ids {
                renamed_zones.insert(former.to_string(), current.to_string());
            }
        }
        Places {
            tables: Tables::read(),
            renamed_zones,
        }
    }

    #[must_use]
    pub(super) fn current_id<'id>(&'id self, zone: &'id str) -> &'id str {
        self.renamed_zones.get(zone).map_or(zone, String::as_str)
    }

    #[must_use]
    pub(super) fn home_city(&self, zone: &str, chosen: Option<&str>) -> Option<&City> {
        let zone = self.current_id(zone);
        chosen
            .and_then(|id| city_called(&self.tables, id))
            .filter(|city| city.zone == zone)
            .or_else(|| self.tables.city_of_zone(zone))
    }
}

#[must_use]
pub(super) fn place_of(city: &City, tables: &Tables) -> String {
    let country = tables.country_name(city.country_code());
    let mut parts: Vec<&str> = Vec::new();
    for part in [city.state, country] {
        if !part.is_empty() && part != city.name() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        country.to_string()
    } else {
        parts.join(", ")
    }
}

#[must_use]
pub(super) fn found(tables: &Tables, query: &str, home: &Home<'_>) -> Vec<Value> {
    let query = query.trim();
    if query.is_empty() {
        let elsewhere = tables
            .biggest_of_each_country()
            .into_iter()
            .filter(|city| home.city != Some(city));
        return home
            .city
            .into_iter()
            .chain(elsewhere)
            .take(MOST_SHOWN)
            .filter_map(|city| row(city, tables, home))
            .collect();
    }
    if let Some(offset) = offset_asked(query) {
        return zones_at(tables, offset, home);
    }
    let cities = tables
        .cities_named(query)
        .into_iter()
        .take(MOST_SHOWN)
        .filter_map(|city| row(city, tables, home));
    let plain = plain_name(query);
    let utc = UTC_NAMES.contains(&plain.as_str()).then(|| utc_row(home));
    utc.into_iter().chain(cities).collect()
}

#[must_use]
pub(super) fn row(city: &City, tables: &Tables, home: &Home<'_>) -> Option<Value> {
    let offset = offset_minutes(city.zone, home.now)?;
    Some(json!({
        "id": id_of(city),
        "name": city.name(),
        "place": place_of(city, tables),
        "gap": gap(offset, home),
        "offset": offset,
        "latitude": city.latitude,
        "longitude": city.longitude,
        "chosen": home.city == Some(city),
    }))
}

fn utc_row(home: &Home<'_>) -> Value {
    json!({
        "id": UTC,
        "name": UTC,
        "place": UTC_IN_FULL,
        "gap": gap(0, home),
        "offset": 0,
        "latitude": Value::Null,
        "longitude": Value::Null,
        "chosen": home.city.is_none() && home.zone.ends_with(UTC),
    })
}

fn zones_at(tables: &Tables, offset: i32, home: &Home<'_>) -> Vec<Value> {
    let mut rows: Vec<Value> = (offset == 0).then(|| utc_row(home)).into_iter().collect();
    rows.extend(
        tables
            .zones
            .iter()
            .filter(|zone| offset_minutes(zone.id, home.now) == Some(offset))
            .filter_map(|zone| tables.cities.iter().find(|city| city.zone == zone.id))
            .filter_map(|city| row(city, tables, home)),
    );
    rows
}

#[must_use]
pub(super) fn offset_minutes(zone: &str, now: Timestamp) -> Option<i32> {
    let seconds = TimeZone::get(zone).ok()?.to_offset(now).seconds();
    Some(seconds / SECONDS_PER_MINUTE)
}

fn gap(offset: i32, home: &Home<'_>) -> String {
    let from_home = offset - offset_minutes(home.zone, home.now).unwrap_or_default();
    if from_home == 0 {
        return "same time as you".to_string();
    }
    let hours = from_home.abs() / MINUTES_PER_HOUR;
    let minutes = from_home.abs() % MINUTES_PER_HOUR;
    let direction = if from_home > 0 { "ahead" } else { "behind" };
    match (hours, minutes) {
        (0, minutes) => format!("{minutes}\u{a0}min {direction}"),
        (hours, 0) => format!("{hours}\u{a0}h {direction}"),
        (hours, minutes) => format!("{hours}\u{a0}h\u{a0}{minutes}\u{a0}min {direction}"),
    }
}

fn offset_asked(query: &str) -> Option<i32> {
    let lower = query.to_lowercase();
    let after_name = ["utc", "gmt"]
        .iter()
        .find_map(|name| lower.strip_prefix(name))
        .unwrap_or(&lower)
        .trim_start();
    let named = after_name.len() < lower.len();
    let (sign, digits) = match after_name.chars().next()? {
        '+' => (1, &after_name[1..]),
        '-' => (-1, &after_name[1..]),
        '\u{2212}' => (-1, &after_name['\u{2212}'.len_utf8()..]),
        digit if named && digit.is_ascii_digit() => (1, after_name),
        _ => return None,
    };
    let (hours, minutes) = match digits.split_once([':', '.']) {
        Some((hours, "5")) => (hours, "30"),
        Some((hours, "75")) => (hours, "45"),
        Some(parts) => parts,
        None if (3..=4).contains(&digits.len()) => digits.split_at_checked(digits.len() - 2)?,
        None => (digits, "0"),
    };
    let hours: i32 = hours.trim().parse().ok()?;
    let minutes: i32 = minutes.trim().parse().ok()?;
    let within =
        (0..=FARTHEST_HOURS_FROM_UTC).contains(&hours) && (0..MINUTES_PER_HOUR).contains(&minutes);
    within.then_some(sign * (hours * MINUTES_PER_HOUR + minutes))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn names(tables: &Tables, query: &str, zone: &str) -> Vec<String> {
        let home = Home {
            zone,
            city: tables.city_of_zone(zone),
            now: "2026-12-25T06:00:00Z".parse().unwrap(),
        };
        found(tables, query, &home)
            .iter()
            .map(|row| format!("{} · {}", row["name"], row["gap"]).replace('"', ""))
            .collect()
    }

    #[test]
    fn every_city_has_an_id_of_its_own_that_leads_back_to_it() {
        let tables = Tables::read();
        let ids: HashSet<String> = tables.cities.iter().map(id_of).collect();
        assert_eq!(ids.len(), tables.cities.len());
        for city in tables.cities.iter().step_by(97) {
            assert_eq!(city_called(&tables, &id_of(city)), Some(city));
        }
        assert_eq!(city_called(&tables, "UTC"), None);
    }

    #[test]
    fn a_found_city_says_how_far_its_time_is_from_yours() {
        let tables = Tables::read();
        let first = |query: &str| names(&tables, query, "Asia/Kolkata")[0].clone();
        assert_eq!(first("nashik"), "Nashik · same time as you");
        assert_eq!(first("tokyo"), "Tokyo · 3\u{a0}h\u{a0}30\u{a0}min ahead");
        assert_eq!(first("kathmandu"), "Kathmandu · 15\u{a0}min ahead");
        assert_eq!(first("utc"), "UTC · 5\u{a0}h\u{a0}30\u{a0}min behind");
    }

    #[test]
    fn with_nothing_typed_your_city_comes_before_the_biggest_of_each_country() {
        let tables = Tables::read();
        let listed = names(&tables, " ", "Asia/Kolkata");
        assert!(listed[0].starts_with("Kolkata"));
        assert!(listed[1].starts_with("Shanghai"));
        assert_eq!(listed.len(), MOST_SHOWN);
    }

    #[test]
    fn an_offset_finds_the_biggest_city_of_each_zone_that_far_from_utc() {
        let tables = Tables::read();
        assert!(names(&tables, "UTC+9", "UTC")[0].starts_with("Tokyo"));
        assert!(names(&tables, "+5:30", "UTC")[0].starts_with("Mumbai"));
        assert!(names(&tables, "GMT+0", "UTC")[0].starts_with("UTC"));
        assert_eq!(offset_asked("utc-3"), Some(-180));
        for spelled in ["+0530", "+530", "+5.5", "UTC+5:30", "utc 5:30", "gmt+05:30"] {
            assert_eq!(offset_asked(spelled), Some(330), "{spelled}");
        }
        assert_eq!(offset_asked("UTC9"), Some(540));
        assert_eq!(offset_asked("+99"), None);
        assert_eq!(offset_asked("9"), None);
        assert_eq!(offset_asked("utc"), None);
    }

    #[test]
    fn home_is_the_chosen_city_only_while_the_zone_is_still_its_own() {
        let places = Places::read();
        let home = |zone: &str| places.home_city(zone, Some("IN.16 Nashik")).map(City::name);
        assert_eq!(home("Asia/Kolkata"), Some("Nashik"));
        assert_eq!(home("Europe/Berlin"), Some("Berlin"));
        assert_eq!(home("UTC"), None);
    }

    #[test]
    fn a_place_names_no_state_or_country_twice() {
        let tables = Tables::read();
        let place = |id: &str| place_of(city_called(&tables, id).unwrap(), &tables);
        assert_eq!(place("IN.16 Nashik"), "Maharashtra, India");
        assert_eq!(place("SG. Singapore"), "Singapore");
    }
}
