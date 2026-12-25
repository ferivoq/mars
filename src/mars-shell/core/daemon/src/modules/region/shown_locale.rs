use jiff::civil::Weekday;
use mars_places::Tables;
use serde_json::Value;
use serde_json::json;

use super::languages::Language;
use super::locale_source::LocaleSources;
use super::locales::OldUntilSignOut;
use super::locales::SystemLocale;

pub(super) struct ShownLocale {
    pub chosen: SystemLocale,
    session: SystemLocale,
    language: Option<Language>,
    formats: Option<Language>,
}

impl ShownLocale {
    #[must_use]
    pub(super) fn read() -> ShownLocale {
        let chosen = SystemLocale::chosen();
        let mut sources = LocaleSources::installed();
        ShownLocale {
            session: SystemLocale::of_this_session(),
            language: Language::of(&chosen.language, &mut sources),
            formats: Language::of(&chosen.formats, &mut sources),
            chosen,
        }
    }

    #[must_use]
    pub(super) fn first_weekday(&self) -> Weekday {
        self.formats
            .as_ref()
            .map_or(Weekday::Monday, |formats| formats.facts().first_weekday)
    }

    #[must_use]
    pub(super) fn month_first(&self) -> bool {
        self.formats
            .as_ref()
            .is_some_and(|formats| formats.facts().month_first)
    }

    #[must_use]
    pub(super) fn language(&self) -> Value {
        let id = &self.chosen.language;
        let name = self.language.as_ref().map_or(id, |language| &language.name);
        let paper = self.language.as_ref().map(paper_name);
        json!({"id": id, "name": name, "paper": paper})
    }

    #[must_use]
    pub(super) fn formats(&self, tables: Option<&Tables>) -> Value {
        let id = &self.chosen.formats;
        let country = self.formats.as_ref().map(|formats| {
            tables
                .map(|tables| tables.country_name(formats.country_code()))
                .filter(|name| !name.is_empty())
                .unwrap_or(&formats.facts().territory)
        });
        json!({
            "id": id,
            "country_code": self.formats.as_ref().map(Language::country_code),
            "country": country.unwrap_or(id),
            "paper": self.formats.as_ref().map(paper_name),
            "same_as_language": self.chosen.formats_follow_language(),
        })
    }

    #[must_use]
    pub(super) fn waits_for_sign_out(&self) -> Option<&'static str> {
        self.chosen.old_in(&self.session).map(|old| match old {
            OldUntilSignOut::Language => "language",
            OldUntilSignOut::Formats => "formats",
        })
    }
}

fn paper_name(language: &Language) -> &'static str {
    language.facts().paper.name()
}
