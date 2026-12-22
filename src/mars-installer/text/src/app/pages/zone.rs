use jiff::Timestamp;
use mars_install_proto::Answer;
use mars_install_proto::Request;
use mars_install_proto::ZoneRank;
use mars_install_proto::plain_name;

use crate::app::flow::Flow;
use crate::app::pending::Pending;
use crate::app::pick::PickWords;
use crate::app::pick::SHOWN;
use crate::app::pick::Shown;
use crate::catalog::Catalog;
use crate::catalog::Zone;
use crate::draw::Hint;
use crate::draw::Page;
use crate::input::Key;
use crate::words::common;
use crate::words::keys;
use crate::words::zone;

const UTC: &str = "utc";
const GMT: &str = "gmt";

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Name(ZoneRank),
    Offset { longer: bool },
}

struct ZoneQuery<'query> {
    first: [Option<&'query str>; 2],
    chosen: &'query str,
    query: &'query str,
    now: Timestamp,
}

fn squeezed(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| if letter == '−' { '-' } else { letter })
        .collect()
}

fn offset_asked(query: &str) -> Option<String> {
    let squeezed = squeezed(query);
    let offset = squeezed
        .strip_prefix(UTC)
        .or_else(|| squeezed.strip_prefix(GMT))
        .unwrap_or(&squeezed);
    offset
        .starts_with(['+', '-'])
        .then(|| format!("{UTC}{offset}"))
}

fn found<'catalog>(catalog: &'catalog Catalog, query: &str, now: Timestamp) -> Vec<&'catalog Zone> {
    let offset = offset_asked(query);
    let plain_query = plain_name(query);
    let match_of = |entry: &Zone| match &offset {
        Some(offset) => squeezed(&entry.offset_at(now))
            .strip_prefix(offset.as_str())
            .map(|rest| Match::Offset {
                longer: !rest.is_empty(),
            }),
        None => entry.names.rank(&plain_query).map(Match::Name),
    };
    let mut matched: Vec<(Match, &Zone)> = catalog
        .zones
        .iter()
        .filter_map(|entry| Some((match_of(entry)?, entry)))
        .collect();
    matched.sort_by(|(left, _), (right, _)| left.cmp(right));
    matched.into_iter().map(|(_, entry)| entry).collect()
}

fn shown<'catalog>(catalog: &'catalog Catalog, asked: &ZoneQuery<'_>) -> Vec<&'catalog Zone> {
    if !asked.query.is_empty() {
        let mut found = found(catalog, asked.query, asked.now);
        found.truncate(SHOWN);
        return found;
    }
    let mut picks: Vec<&Zone> = Vec::new();
    let first: Vec<&Zone> = asked
        .first
        .iter()
        .flatten()
        .filter_map(|id| catalog.zone(id))
        .collect();
    for entry in first.iter().copied() {
        if !picks.iter().any(|pick| pick.place.id == entry.place.id) {
            picks.push(entry);
        }
    }
    if let Some(anchor) = first.first() {
        let offset = anchor.offset_at(asked.now);
        let same_country = |entry: &Zone| {
            !anchor.place.country.is_empty() && entry.place.country == anchor.place.country
        };
        let same_offset = |entry: &Zone| entry.offset_at(asked.now) == offset;
        for belongs in [&same_country as &dyn Fn(&Zone) -> bool, &same_offset] {
            for entry in &catalog.zones {
                if picks.len() >= SHOWN {
                    break;
                }
                if belongs(entry) && !picks.iter().any(|pick| pick.place.id == entry.place.id) {
                    picks.push(entry);
                }
            }
        }
    }
    if let Some(entry) = catalog.zone(asked.chosen)
        && !picks.iter().any(|pick| pick.place.id == entry.place.id)
    {
        picks.truncate(SHOWN - 1);
        picks.push(entry);
    }
    picks
}

impl Flow {
    fn zone_query<'query>(&'query self, query: &'query str) -> ZoneQuery<'query> {
        ZoneQuery {
            first: [
                self.catalog.live_zone.as_deref(),
                Some(self.language().zone),
            ],
            chosen: &self.zone.chosen,
            query,
            now: self.wall,
        }
    }

    pub(in crate::app) fn zone_key(&mut self, key: &Key) {
        let catalog = &self.catalog;
        let live_zone = catalog.live_zone.clone();
        let language_zone = self.language().zone;
        let chosen = self.zone.chosen.clone();
        let now = self.wall;
        self.zone.press(key, |query| {
            let asked = ZoneQuery {
                first: [live_zone.as_deref(), Some(language_zone)],
                chosen: &chosen,
                query,
                now,
            };
            shown(catalog, &asked)
                .into_iter()
                .map(|entry| entry.place.id.clone())
                .collect()
        });
        self.problem = None;
    }

    pub(in crate::app) fn zone_proceed(&mut self) {
        if self.catalog.zone(&self.zone.chosen).is_none() {
            return;
        }
        let answer = Answer::Timezone {
            zone: self.zone.chosen.clone(),
        };
        self.send(Request::Answer { answer }, Pending::Timezone);
    }

    #[must_use]
    pub(in crate::app) fn zone_page(&self) -> Page {
        let query = self.zone.query();
        let now = self.wall;
        let entries: Vec<Shown> = shown(&self.catalog, &self.zone_query(&query))
            .into_iter()
            .map(|entry| Shown {
                id: entry.place.id.clone(),
                title: entry.place_name(),
                caption: zone::caption(&entry.time_at(now), &entry.offset_at(now)),
            })
            .collect();
        let words = PickWords {
            placeholder: zone::SEARCH,
            noun: zone::NOUN,
        };
        let here = self.catalog.zone(&self.zone.chosen);
        let line = here.map_or_else(String::new, |here| {
            zone::line(&here.time_at(now), &here.day_at(now), &here.place.city)
        });
        Page {
            title: zone::TITLE.to_owned(),
            line,
            rows: self.zone.rows(&entries, self.catalog.zones.len(), &words),
            hints: vec![Hint::new(keys::ARROWS, keys::PICK)],
            next: Some(Hint::new(keys::ENTER, common::NEXT).on_if(here.is_some())),
            ..Page::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::Offset;
    use jiff::tz::TimeZone;
    use mars_install_proto::ZoneNames;

    use super::*;
    use crate::catalog::Place;

    fn zone(id: &str, minutes: i32, names: ZoneNames) -> Zone {
        Zone {
            place: Place {
                id: id.to_owned(),
                city: String::new(),
                country: String::new(),
            },
            names,
            tz: TimeZone::fixed(Offset::from_seconds(minutes * 60).unwrap()),
        }
    }

    fn found_ids(query: &str) -> Vec<String> {
        let mut catalog = Catalog::read(false);
        catalog.zones = vec![
            zone(
                "America/Indiana/Indianapolis",
                -300,
                ZoneNames {
                    states: vec!["indiana".to_owned()],
                    ..ZoneNames::default()
                },
            ),
            zone(
                "Asia/Kolkata",
                330,
                ZoneNames {
                    countries: vec!["india".to_owned()],
                    ..ZoneNames::default()
                },
            ),
            zone("Asia/Karachi", 300, ZoneNames::default()),
        ];
        found(&catalog, query, Timestamp::UNIX_EPOCH)
            .into_iter()
            .map(|entry| entry.place.id.clone())
            .collect()
    }

    #[test]
    fn a_country_is_found_before_a_state_that_starts_the_same() {
        assert_eq!(
            found_ids("india"),
            ["Asia/Kolkata", "America/Indiana/Indianapolis"]
        );
    }

    #[test]
    fn an_offset_finds_its_own_zones_first_however_it_is_written() {
        assert_eq!(found_ids("utc+5"), ["Asia/Karachi", "Asia/Kolkata"]);
        for query in ["UTC +5:30", "gmt+5:30", "+5:30"] {
            assert_eq!(found_ids(query), ["Asia/Kolkata"], "{query}");
        }
    }
}
