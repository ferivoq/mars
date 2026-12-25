use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;

use mars_install_proto::CatalogZone;
use mars_install_proto::ZoneNames;
use mars_places::Tables;
use mars_places::Zone;
use mars_places::plain_name;

use crate::answers::zone_exists;

const UTC: &str = "UTC";
const NO_COUNTRY: &str = "";

#[must_use]
pub(super) fn zones(
    zone_table: &str,
    zone_links: &str,
    zoneinfo_dir: &Path,
    tables: &Tables,
) -> Vec<CatalogZone> {
    let by_id = country_of_each_zone(zone_table);
    let former_ids = mars_places::former_ids(zone_links);
    let known: HashMap<&str, (usize, &Zone)> = tables
        .zones
        .iter()
        .enumerate()
        .map(|(position, zone)| (zone.id, (position, zone)))
        .collect();
    let cities = city_names_by_zone(tables);
    let mut listed: Vec<(&str, &str)> = by_id
        .iter()
        .map(|(id, country_code)| (*id, *country_code))
        .filter(|(id, _)| zone_exists(zoneinfo_dir, id))
        .collect();
    listed.sort_by_key(|(id, _)| known.get(id).map_or(usize::MAX, |(position, _)| *position));
    listed
        .into_iter()
        .map(|(id, country_code)| {
            let former = former_ids
                .get(id)
                .into_iter()
                .flatten()
                .copied()
                .filter(|former| !by_id.contains_key(former));
            let zone = known.get(id).map(|(_, zone)| *zone);
            let of_zone = |names: fn(&Zone) -> &Vec<&'static str>| {
                plain(
                    zone.into_iter()
                        .flat_map(|zone| names(zone).iter().copied()),
                )
            };
            let country = tables.country(country_code);
            CatalogZone {
                id: id.to_owned(),
                country_code: country_code.to_owned(),
                names: ZoneNames {
                    countries: plain(
                        country
                            .into_iter()
                            .flat_map(|country| country.names.iter().copied()),
                    ),
                    codes: of_zone(|zone| &zone.codes),
                    states: of_zone(|zone| &zone.states),
                    partial_states: of_zone(|zone| &zone.partial_states),
                    cities: plain(
                        [city_of(id), id]
                            .into_iter()
                            .chain(former.flat_map(|former| [city_of(former), former]))
                            .chain(cities.get(id).into_iter().flatten().copied()),
                    ),
                },
            }
        })
        .collect()
}

fn country_of_each_zone(zone_table: &str) -> BTreeMap<&str, &str> {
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
    by_id
}

fn city_names_by_zone(tables: &Tables) -> HashMap<&str, Vec<&str>> {
    let mut cities: HashMap<&str, Vec<&str>> = HashMap::new();
    for city in &tables.cities {
        cities
            .entry(city.zone)
            .or_default()
            .extend(city.all_names());
    }
    cities
}

fn city_of(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

fn plain<'name>(names: impl Iterator<Item = &'name str>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .map(plain_name)
        .filter(|name| seen.insert(name.clone()))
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

    fn listed() -> Vec<CatalogZone> {
        let dir = tempfile::tempdir().unwrap();
        for zone in ["America/Argentina/Buenos_Aires", "Asia/Kolkata", "UTC"] {
            let path = dir.path().join(zone);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"TZif2\0\0\0").unwrap();
        }
        zones(ZONE_TABLE, ZONE_LINKS, dir.path(), &Tables::read())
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
