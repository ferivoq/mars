use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use jiff::Timestamp;
use jiff::ToSpan;
use jiff::tz::TimeZone;
use mars_install_proto::CatalogZone;
use mars_install_proto::ZoneNames;
use mars_install_proto::plain_name;

use super::places::Places;
use crate::answers::zone_exists;

const UTC: &str = "UTC";
const NO_COUNTRY: &str = "";
const HOURS_TO_THE_OTHER_SEASON: i64 = 183 * 24;

#[must_use]
pub(super) fn zones(
    zone_table: &str,
    zoneinfo_dir: &Path,
    places: &Places<'_>,
    now: Timestamp,
) -> Vec<CatalogZone> {
    let mut by_id: BTreeMap<&str, &str> = zone_table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut columns = line.split('\t');
            let country_code = columns.next()?;
            let id = columns.nth(1)?;
            Some((id, country_code))
        })
        .collect();
    by_id.insert(UTC, NO_COUNTRY);
    let mut listed: Vec<(&str, &str)> = by_id
        .iter()
        .map(|(id, country_code)| (*id, *country_code))
        .filter(|(id, _)| zone_exists(zoneinfo_dir, id))
        .collect();
    listed.sort_by_key(|(id, _)| places.position(id));
    listed
        .into_iter()
        .map(|(id, country_code)| {
            let former_ids = places
                .former_ids(id)
                .iter()
                .copied()
                .filter(|former| !by_id.contains_key(former));
            let place = places.place(id);
            let codes = place.map_or(&[][..], |place| &place.codes);
            CatalogZone {
                id: id.to_owned(),
                country_code: country_code.to_owned(),
                names: ZoneNames {
                    countries: plain(places.country(country_code).iter().copied()),
                    codes: plain(
                        clock_codes(zoneinfo_dir, id, now)
                            .iter()
                            .map(String::as_str)
                            .chain(codes.iter().copied()),
                    ),
                    states: plain(place.iter().flat_map(|place| place.states.iter().copied())),
                    partial_states: plain(
                        place
                            .iter()
                            .flat_map(|place| place.partial_states.iter().copied()),
                    ),
                    cities: plain(
                        [city_of(id), id]
                            .into_iter()
                            .chain(former_ids.flat_map(|former| [city_of(former), former]))
                            .chain(place.iter().flat_map(|place| place.cities.iter().copied())),
                    ),
                },
            }
        })
        .collect()
}

fn city_of(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

fn plain<'name>(names: impl Iterator<Item = &'name str>) -> Vec<String> {
    let mut plain: Vec<String> = Vec::new();
    for name in names.map(plain_name) {
        if !plain.contains(&name) {
            plain.push(name);
        }
    }
    plain
}

fn clock_codes(zoneinfo_dir: &Path, id: &str, now: Timestamp) -> Vec<String> {
    let Some(zone) = fs::read(zoneinfo_dir.join(id))
        .ok()
        .and_then(|rules| TimeZone::tzif(id, &rules).ok())
    else {
        return Vec::new();
    };
    [now, now + HOURS_TO_THE_OTHER_SEASON.hours()]
        .into_iter()
        .map(|when| zone.to_offset_info(when).abbreviation().to_owned())
        .filter(|code| code.chars().all(char::is_alphabetic))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const ZONE_TABLE: &str = "\
# tzdb timezone descriptions
AR\t-3436-05827\tAmerica/Argentina/Buenos_Aires\tBuenos Aires (BA, CF)
IN\t+2232+08822\tAsia/Kolkata
XX\t+0000+00000\tAtlantis/Capital
";
    const ZONE_LINKS: &str = "\
L Asia/Kolkata Asia/Calcutta
L America/Argentina/Buenos_Aires America/Buenos_Aires
";
    const INDIA_RULES: &[u8] = b"TZif2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x01\0\0\0\x04\0\0\0\0\0\0IST\0TZif2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x01\0\0\0\x04\0\0\x4d\x58\0\0IST\0\nIST-5:30\n";

    fn listed() -> Vec<CatalogZone> {
        let dir = tempfile::tempdir().unwrap();
        for (zone, rules) in [
            ("America/Argentina/Buenos_Aires", &b"TZif2\0\0\0"[..]),
            ("Asia/Kolkata", INDIA_RULES),
            ("UTC", &b"TZif2\0\0\0"[..]),
        ] {
            let path = dir.path().join(zone);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, rules).unwrap();
        }
        let now = "2026-12-22T14:00:00Z".parse().unwrap();
        zones(ZONE_TABLE, dir.path(), &Places::shipped(ZONE_LINKS), now)
    }

    #[test]
    fn zones_are_the_table_with_utc_and_only_those_tzdata_ships_most_people_first() {
        let zones = listed();
        let listed: Vec<(&str, &str)> = zones
            .iter()
            .map(|zone| (zone.id.as_str(), zone.country_code.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("Asia/Kolkata", "IN"),
                ("America/Argentina/Buenos_Aires", "AR"),
                ("UTC", ""),
            ]
        );
    }

    #[test]
    fn a_zone_goes_by_its_country_code_states_cities_and_former_names() {
        let zones = listed();
        let india = &zones[0].names;
        for query in [
            "india",
            "ist",
            "maharashtra",
            "mumbai",
            "bombay",
            "calcutta",
            "kolkata",
        ] {
            assert!(india.rank(query).is_some(), "{query}");
        }
        assert_eq!(india.codes, ["ist"]);
        assert!(zones[1].names.rank("argentina").is_some());
    }
}
