use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use jiff::civil::Weekday;

use crate::util::system_root;

const INSTALLED: &str = "usr/share/i18n/locales";
const CATEGORY_START: &str = "LC_";
const CATEGORY_END: &str = "END LC_";
const COPIED_FROM: &str = "copy";
const KEYS: [&str; 10] = [
    "language",
    "territory",
    "lang_name",
    "country_name",
    "lang_term",
    "d_fmt",
    "date_fmt",
    "week",
    "first_weekday",
    "height",
];
const LONGEST_COPY_CHAIN: usize = 5;
const LETTER_HEIGHT_MM: &str = "279";
const WEEK_FROM_MONDAY: &str = "19971201";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Paper {
    #[default]
    A4,
    Letter,
}

impl Paper {
    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::Letter => "Letter",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LocaleFacts {
    pub language: String,
    pub territory: String,
    pub own_language: String,
    pub own_territory: String,
    pub language_code: String,
    pub first_weekday: Weekday,
    pub month_first: bool,
    pub paper: Paper,
}

#[derive(Default)]
struct Source {
    values: HashMap<(String, &'static str), String>,
    copies: HashMap<String, String>,
}

pub(super) struct LocaleSources {
    folder: PathBuf,
    read: HashMap<String, Source>,
}

impl LocaleSources {
    #[must_use]
    pub(super) fn installed() -> LocaleSources {
        LocaleSources::in_folder(&system_root().join(INSTALLED))
    }

    #[must_use]
    pub(super) fn in_folder(folder: &Path) -> LocaleSources {
        LocaleSources {
            folder: folder.to_path_buf(),
            read: HashMap::new(),
        }
    }

    pub(super) fn facts(&mut self, id: &str) -> Option<LocaleFacts> {
        let source = source_file(id);
        let language = self.value(&source, "LC_IDENTIFICATION", "language")?;
        let territory = self
            .value(&source, "LC_IDENTIFICATION", "territory")
            .unwrap_or_default();
        let mut address = |key| {
            self.value(&source, "LC_ADDRESS", key)
                .filter(|value| !value.is_empty())
        };
        let own_language = address("lang_name");
        let own_territory = address("country_name");
        let language_code = address("lang_term").unwrap_or_default();
        let mut time = |key| self.value(&source, "LC_TIME", key).unwrap_or_default();
        let month_first = month_first(&time("d_fmt")) && month_first(&time("date_fmt"));
        let first_weekday = first_weekday(&time("week"), &time("first_weekday"));
        let height = self.value(&source, "LC_PAPER", "height");
        Some(LocaleFacts {
            own_language: own_language.unwrap_or_else(|| language.clone()),
            own_territory: own_territory.unwrap_or_else(|| territory.clone()),
            language,
            territory,
            language_code,
            first_weekday,
            month_first,
            paper: if height.as_deref() == Some(LETTER_HEIGHT_MM) {
                Paper::Letter
            } else {
                Paper::A4
            },
        })
    }

    fn value(&mut self, source: &str, category: &str, key: &'static str) -> Option<String> {
        let mut source = source.to_string();
        for _ in 0..LONGEST_COPY_CHAIN {
            let read = self.source(&source);
            if let Some(value) = read.values.get(&(category.to_string(), key)) {
                return Some(value.clone());
            }
            source = read.copies.get(category)?.clone();
        }
        None
    }

    fn source(&mut self, name: &str) -> &Source {
        let folder = &self.folder;
        self.read.entry(name.to_string()).or_insert_with(|| {
            fs::read_to_string(folder.join(name))
                .map(|text| source_in(&text))
                .unwrap_or_default()
        })
    }
}

fn source_in(text: &str) -> Source {
    let mut source = Source::default();
    let mut category = "";
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with(CATEGORY_END) {
            category = "";
        } else if line.starts_with(CATEGORY_START) {
            category = line;
        } else if !category.is_empty()
            && let Some((key, value)) = line.split_once(char::is_whitespace)
        {
            let value = value.trim().trim_matches('"');
            if key == COPIED_FROM {
                source
                    .copies
                    .insert(category.to_string(), value.to_string());
            } else if let Some(key) = KEYS.iter().find(|known| **known == key) {
                source
                    .values
                    .insert((category.to_string(), key), spelled_out(value));
            }
        }
    }
    source
}

fn spelled_out(value: &str) -> String {
    let mut spelled = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((before, coded)) = rest.split_once("<U") {
        spelled.push_str(before);
        let letter = coded.split_once('>').and_then(|(code, after)| {
            Some((char::from_u32(u32::from_str_radix(code, 16).ok()?)?, after))
        });
        if let Some((letter, after)) = letter {
            spelled.push(letter);
            rest = after;
        } else {
            spelled.push_str("<U");
            rest = coded;
        }
    }
    spelled.push_str(rest);
    spelled
}

#[must_use]
fn source_file(id: &str) -> String {
    let (base, modifier) = id.split_once('@').unwrap_or((id, ""));
    let (language_and_country, _) = base.split_once('.').unwrap_or((base, ""));
    if modifier.is_empty() {
        language_and_country.to_string()
    } else {
        format!("{language_and_country}@{modifier}")
    }
}

fn month_first(date_format: &str) -> bool {
    date_format
        .split('%')
        .skip(1)
        .filter_map(|field| {
            field
                .trim_start_matches(['-', '_', '0', '^', '#', 'E', 'O'])
                .chars()
                .next()
        })
        .find_map(|field| match field {
            'm' | 'b' | 'B' | 'h' | 'D' | 'F' => Some(true),
            'd' | 'e' => Some(false),
            _ => None,
        })
        .unwrap_or_default()
}

fn first_weekday(week: &str, first_weekday: &str) -> Weekday {
    let counted_from = if week.split(';').nth(1) == Some(WEEK_FROM_MONDAY) {
        Weekday::Monday
    } else {
        Weekday::Sunday
    };
    let days_after: i64 = first_weekday.parse().map_or(0, |day: i64| day - 1);
    counted_from.wrapping_add(days_after)
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    const GERMAN: &str = "LC_IDENTIFICATION\nlanguage \"German\"\nterritory \"Germany\"\nEND \
                          LC_IDENTIFICATION\nLC_TIME\nd_fmt \"%d.%m.%Y\"\ndate_fmt \"%a %-d. %b\"\n\
                          week 7;19971130;4\nfirst_weekday 2\nEND LC_TIME\nLC_ADDRESS\ncountry_name \
                          \"Deutschland\"\nlang_name \"Deutsch\"\nlang_term \"deu\"\nEND \
                          LC_ADDRESS\nLC_PAPER\nheight 297\nEND LC_PAPER\n";
    const AUSTRIAN: &str = "LC_IDENTIFICATION\nlanguage \"Austrian German\"\nterritory \
                            \"Austria\"\nEND LC_IDENTIFICATION\nLC_TIME\ncopy \"de_DE\"\nEND \
                            LC_TIME\nLC_ADDRESS\ncountry_name \"<U00D6>sterreich\"\nlang_name \
                            \"Deutsch\"\nEND LC_ADDRESS\nLC_PAPER\ncopy \"loop\"\nEND LC_PAPER\n";

    fn with_sources(case: &str, looks: impl FnOnce(&mut LocaleSources)) {
        let folder = env::temp_dir().join(format!("mars-core-locales-{case}-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("de_DE"), GERMAN).unwrap();
        fs::write(folder.join("de_AT"), AUSTRIAN).unwrap();
        fs::write(folder.join("loop"), "LC_PAPER\ncopy \"loop\"\n").unwrap();
        looks(&mut LocaleSources::in_folder(&folder));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_locale_says_its_names_first_weekday_and_paper() {
        with_sources("german", |sources| {
            let german = sources.facts("de_DE.UTF-8").unwrap();
            assert_eq!(german.own_language, "Deutsch");
            assert_eq!(german.own_territory, "Deutschland");
            assert_eq!(german.language_code, "deu");
            assert_eq!(german.first_weekday, Weekday::Monday);
            assert_eq!(german.paper, Paper::A4);
            assert!(!german.month_first);
            assert!(sources.facts("xx_XX.UTF-8").is_none());
        });
    }

    #[test]
    fn what_a_locale_copies_is_followed_and_a_copy_of_itself_ends() {
        with_sources("austrian", |sources| {
            let austrian = sources.facts("de_AT").unwrap();
            assert_eq!(austrian.own_territory, "Österreich");
            assert_eq!(austrian.first_weekday, Weekday::Monday);
            assert_eq!(austrian.paper, Paper::A4);
        });
    }

    #[test]
    fn the_month_comes_first_only_where_dates_are_written_so() {
        assert!(month_first("%m//%d//%Y"));
        assert!(month_first("%a %b %e %r"));
        assert!(!month_first("%a %-d %b"));
        assert!(!month_first(""));
    }

    #[test]
    fn a_week_is_counted_from_its_base_day() {
        assert_eq!(first_weekday("7;19971130;1", ""), Weekday::Sunday);
        assert_eq!(first_weekday("7;19971130;1", "7"), Weekday::Saturday);
        assert_eq!(first_weekday("7;19971201;4", "1"), Weekday::Monday);
    }

    #[test]
    fn a_locale_is_read_from_its_source_without_the_character_set() {
        assert_eq!(source_file("en_US.UTF-8"), "en_US");
        assert_eq!(source_file("ca_ES.UTF-8@valencia"), "ca_ES@valencia");
        assert_eq!(source_file("sr_RS@latin"), "sr_RS@latin");
    }
}
