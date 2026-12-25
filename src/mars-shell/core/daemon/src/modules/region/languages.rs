use std::cmp::Reverse;
use std::collections::HashMap;

use mars_places::Closeness;
use mars_places::Country;
use mars_places::Tables;
use mars_places::closest;
use mars_places::plain_name;
use serde_json::Value;
use serde_json::json;

use super::locale_source::LocaleFacts;
use super::locale_source::LocaleSources;

pub(super) struct Language {
    pub id: String,
    pub name: String,
    english_name: String,
    country_code: String,
    facts: LocaleFacts,
    plain_names: Vec<String>,
}

impl Language {
    pub(super) fn of(id: &str, sources: &mut LocaleSources) -> Option<Language> {
        let facts = sources.facts(id)?;
        let modifier = id
            .split_once('@')
            .map(|(_, modifier)| capitalised(modifier));
        let named = |language: &str, territory: &str| {
            let details: Vec<&str> = [Some(territory), modifier.as_deref()]
                .into_iter()
                .flatten()
                .filter(|detail| !detail.is_empty())
                .collect();
            if details.is_empty() {
                capitalised(language)
            } else {
                format!("{} ({})", capitalised(language), details.join(", "))
            }
        };
        let name = named(&facts.own_language, &facts.own_territory);
        let english_name = named(&facts.language, &facts.territory);
        Some(Language {
            id: id.to_string(),
            plain_names: vec![plain_name(&name), plain_name(&english_name)],
            name,
            english_name,
            country_code: country_code_of(id).to_string(),
            facts,
        })
    }

    #[must_use]
    pub(super) fn facts(&self) -> &LocaleFacts {
        &self.facts
    }

    #[must_use]
    pub(super) fn country_code(&self) -> &str {
        &self.country_code
    }

    fn how_typical(
        &self,
        tables: &Tables,
        cities: &HashMap<&str, usize>,
    ) -> (usize, Reverse<usize>) {
        let country = tables.country(&self.country_code);
        let spoken = country.and_then(|country| how_spoken(country, &self.id));
        let cities = cities.get(self.country_code.as_str()).copied();
        (
            spoken.unwrap_or(usize::MAX),
            Reverse(cities.unwrap_or_default()),
        )
    }

    #[must_use]
    fn row(&self) -> Value {
        let says_so_itself = self.facts.language.contains(&self.facts.own_language);
        let english_name = (!says_so_itself).then_some(&self.english_name);
        json!({"id": self.id, "name": self.name, "english_name": english_name})
    }
}

pub(super) struct Languages(Vec<Language>);

impl Languages {
    #[must_use]
    pub(super) fn listed(ids: &[String], mut sources: LocaleSources) -> Languages {
        let mut languages: Vec<Language> = ids
            .iter()
            .filter_map(|id| Language::of(id, &mut sources))
            .collect();
        languages.sort_by(|one, other| one.english_name.cmp(&other.english_name));
        Languages(languages)
    }

    #[must_use]
    pub(super) fn named(&self, query: &str, home: Option<&Country>, tables: &Tables) -> Vec<Value> {
        let query = plain_name(query);
        let mut found: Vec<(Closeness, Reverse<bool>, usize, &Language)> = self
            .0
            .iter()
            .filter_map(|language| {
                let closeness = closest(&language.plain_names, &query)?;
                let at_home = home.is_some_and(|home| home.code == language.country_code);
                let spoken = home.filter(|_| at_home).map_or(usize::MAX, |home| {
                    how_spoken(home, &language.id).unwrap_or(home.languages.len())
                });
                Some((closeness, Reverse(at_home), spoken, language))
            })
            .collect();
        if !query.is_empty() {
            let cities = tables.cities_by_country();
            found.sort_by_cached_key(|(.., language)| language.how_typical(tables, &cities));
        }
        found.sort_by_key(|(closeness, at_home, spoken, _)| (*closeness, *at_home, *spoken));
        found
            .into_iter()
            .map(|(.., language)| language.row())
            .collect()
    }

    #[must_use]
    pub(super) fn countries_named(
        &self,
        query: &str,
        language: &str,
        tables: &Tables,
    ) -> Vec<Value> {
        let query = plain_name(query);
        let mut in_country: HashMap<&str, Vec<&Language>> = HashMap::new();
        for listed in &self.0 {
            in_country
                .entry(&listed.country_code)
                .or_default()
                .push(listed);
        }
        let mut found: Vec<(Closeness, &Country, &Language)> = tables
            .countries()
            .filter_map(|country| {
                let names: Vec<String> =
                    country.names.iter().map(|name| plain_name(name)).collect();
                let closeness = closest(&names, &query)?;
                let formats = in_country.get(country.code)?.iter().min_by_key(|listed| {
                    (
                        Reverse(language_of(&listed.id) == language_of(language)),
                        how_spoken(country, &listed.id).unwrap_or(country.languages.len()),
                        listed.id.contains('@'),
                    )
                })?;
                Some((closeness, country, *formats))
            })
            .collect();
        found.sort_by_key(|(closeness, country, _)| (*closeness, country.names.first()));
        found
            .into_iter()
            .map(|(_, country, formats)| {
                json!({
                    "id": formats.id,
                    "country_code": country.code,
                    "name": country.names.first(),
                    "paper": formats.facts.paper.name(),
                })
            })
            .collect()
    }
}

#[must_use]
fn country_code_of(id: &str) -> &str {
    let (_, after) = id.split_once('_').unwrap_or((id, ""));
    after.split(['.', '@']).next().unwrap_or_default()
}

fn language_of(id: &str) -> &str {
    id.split(['_', '.', '@']).next().unwrap_or(id)
}

fn how_spoken(country: &Country, id: &str) -> Option<usize> {
    let language = language_of(id);
    country
        .languages
        .iter()
        .position(|spoken| spoken.split('-').next() == Some(language))
}

fn capitalised(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::Weekday;

    use super::super::locale_source::Paper;
    use super::*;

    fn language(id: &str, english: &str, own: (&str, &str), territory: &str) -> Language {
        let name = format!("{} ({})", own.0, own.1);
        let english_name = format!("{english} ({territory})");
        Language {
            id: id.to_string(),
            country_code: country_code_of(id).to_string(),
            plain_names: vec![plain_name(&name), plain_name(&english_name)],
            facts: LocaleFacts {
                language: english.to_string(),
                territory: territory.to_string(),
                own_language: own.0.to_string(),
                own_territory: own.1.to_string(),
                language_code: String::new(),
                first_weekday: Weekday::Monday,
                month_first: false,
                paper: Paper::A4,
            },
            name,
            english_name,
        }
    }

    fn languages() -> Languages {
        Languages(vec![
            language("en_IN", "English", ("English", "India"), "India"),
            language(
                "en_US.UTF-8",
                "English",
                ("English", "United States"),
                "United States",
            ),
            language("fr_FR.UTF-8", "French", ("Français", "France"), "France"),
            language(
                "de_DE.UTF-8",
                "German",
                ("Deutsch", "Deutschland"),
                "Germany",
            ),
            language("hi_IN", "Hindi", ("हिन्दी", "भारत"), "India"),
            language("ta_IN", "Tamil", ("தமிழ்", "இந்தியா"), "India"),
        ])
    }

    fn ids(rows: &[Value]) -> Vec<&str> {
        rows.iter().filter_map(|row| row["id"].as_str()).collect()
    }

    #[test]
    fn the_languages_of_the_country_come_first_the_most_spoken_at_the_top() {
        let tables = Tables::read();
        let rows = languages().named("", tables.country("IN"), &tables);
        assert_eq!(
            ids(&rows),
            [
                "en_IN",
                "hi_IN",
                "ta_IN",
                "en_US.UTF-8",
                "fr_FR.UTF-8",
                "de_DE.UTF-8"
            ]
        );
        assert_eq!(rows[0]["english_name"], Value::Null);
        assert_eq!(rows[1]["english_name"], "Hindi (India)");
    }

    #[test]
    fn a_language_is_found_by_its_own_name_its_english_one_or_its_country() {
        let tables = Tables::read();
        let found = |query: &str| {
            let rows = languages().named(query, None, &tables);
            ids(&rows).first().map(|id| (*id).to_string())
        };
        assert_eq!(found("francais").as_deref(), Some("fr_FR.UTF-8"));
        assert_eq!(found("हिन्दी").as_deref(), Some("hi_IN"));
        assert_eq!(found("german").as_deref(), Some("de_DE.UTF-8"));
        assert_eq!(found("united states").as_deref(), Some("en_US.UTF-8"));
        assert_eq!(found("klingon"), None);
    }

    #[test]
    fn a_language_is_first_offered_as_its_biggest_country_speaks_it() {
        let tables = Tables::read();
        let german = |country: &str| {
            let id = format!("de_{country}.UTF-8");
            language(&id, "German", ("Deutsch", country), country)
        };
        let languages = Languages(vec![german("BE"), german("AT"), german("DE")]);
        assert_eq!(
            ids(&languages.named("german", None, &tables)),
            ["de_DE.UTF-8", "de_AT.UTF-8", "de_BE.UTF-8"]
        );
    }

    #[test]
    fn a_countrys_formats_are_in_the_chosen_language_or_else_its_own() {
        let tables = Tables::read();
        let formats = |query: &str, language: &str| {
            let rows = languages().countries_named(query, language, &tables);
            ids(&rows).first().map(|id| (*id).to_string())
        };
        assert_eq!(formats("india", "en_US.UTF-8").as_deref(), Some("en_IN"));
        assert_eq!(formats("india", "ta_IN").as_deref(), Some("ta_IN"));
        assert_eq!(
            formats("germany", "en_US.UTF-8").as_deref(),
            Some("de_DE.UTF-8")
        );
        assert_eq!(
            formats("usa", "de_DE.UTF-8").as_deref(),
            Some("en_US.UTF-8")
        );
        assert_eq!(formats("atlantis", "en_US.UTF-8"), None);
    }

    #[test]
    fn a_country_code_is_read_from_the_locales_name() {
        assert_eq!(country_code_of("en_US.UTF-8"), "US");
        assert_eq!(country_code_of("ca_ES@valencia"), "ES");
        assert_eq!(country_code_of("eo"), "");
    }
}
