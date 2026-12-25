use jiff::SignedDuration;
use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::json;
use tokio::task;
use tokio::task::JoinError;

use super::cities;
use super::cities::Places;
use super::cities::UTC;
use super::keyboards;
use super::languages::Language;
use super::locale_source::LocaleSources;
use super::locales;
use super::locales::FormatsChoice;
use super::locales::LocaleFailure;
use super::locales::SystemLocale;
use super::locales::WantedLocale;
use super::shown_locale::ShownLocale;
use super::time_date;
use super::time_date::TimeDate;
use super::time_date::TimeSettings;
use super::weekday_names;
use crate::mailbox::CmdError;
use crate::mailbox::Reply;
use crate::modules::theme::settings_file::CLOCK_CITY;
use crate::modules::theme::settings_file::CLOCK_HOURS24;
use crate::modules::theme::settings_file::CLOCK_WEEK_START;
use crate::modules::theme::settings_file::Entry;

const FAILED: &str = "failed";
pub(super) const INTERNAL: &str = "internal";

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Change {
    city: Option<String>,
    ntp: Option<bool>,
    turn_clock: Option<i32>,
    windows_time: Option<bool>,
    hours24: Option<bool>,
    week_start: Option<String>,
    language: Option<String>,
    formats: Option<String>,
}

impl Change {
    pub(super) fn split(
        self,
        time_zone: &str,
        locale: &SystemLocale,
        places: Option<&Places>,
    ) -> Result<(SystemChange, Vec<ClockEntry>), CmdError> {
        let mut entries: Vec<ClockEntry> = Vec::new();
        let mut wanted_zone = None;
        if let Some(id) = self.city {
            let zone = zone_of_city(&id, places)
                .ok_or_else(|| CmdError::not_found(format!("no city {id}")))?;
            let current = places.map_or(time_zone, |places| places.current_id(time_zone));
            wanted_zone = (zone != current).then(|| zone.to_string());
            entries.push((CLOCK_CITY, Entry::Text(id)));
        }
        if let Some(hours24) = self.hours24 {
            entries.push((CLOCK_HOURS24, Entry::Flag(hours24)));
        }
        if let Some(day) = self.week_start {
            if weekday_names::weekday_called(&day).is_none() {
                return Err(CmdError::bad_request(format!("no weekday {day}")));
            }
            entries.push((CLOCK_WEEK_START, Entry::Text(day)));
        }
        let formats = self.formats.map(|formats| {
            if formats.is_empty() {
                FormatsChoice::SameAsLanguage
            } else {
                FormatsChoice::Of(formats)
            }
        });
        let system = SystemChange {
            time_zone: wanted_zone,
            ntp: self.ntp,
            turn_clock: self
                .turn_clock
                .map(|minutes| time_date::distance_to(minutes, time_zone, Timestamp::now())),
            windows_time: self.windows_time,
            keyboard_for: self.language.clone(),
            locale: WantedLocale::chosen(locale, self.language, formats),
        };
        Ok((system, entries))
    }

    #[must_use]
    pub(super) fn names_a_city(&self) -> bool {
        self.city.is_some()
    }
}

pub(super) fn asked<Args: DeserializeOwned>(args: &Value) -> Result<Args, CmdError> {
    serde_json::from_value(args.clone()).map_err(|error| CmdError::bad_request(error.to_string()))
}

pub(super) type ClockEntry = (&'static str, Entry);

fn zone_of_city<'places>(id: &str, places: Option<&'places Places>) -> Option<&'places str> {
    if id == UTC {
        return Some(UTC);
    }
    cities::city_called(&places?.tables, id).map(|city| city.zone)
}

pub(super) struct SystemChange {
    time_zone: Option<String>,
    ntp: Option<bool>,
    turn_clock: Option<SignedDuration>,
    windows_time: Option<bool>,
    locale: Option<WantedLocale>,
    keyboard_for: Option<String>,
}

impl SystemChange {
    #[must_use]
    pub(super) fn is_empty(&self) -> bool {
        !self.changes_time() && self.locale.is_none()
    }

    fn changes_time(&self) -> bool {
        self.time_zone.is_some()
            || self.ntp.is_some()
            || self.turn_clock.is_some()
            || self.windows_time.is_some()
    }

    async fn time_applied(&self, time_date: &TimeDate) -> Result<(), CmdError> {
        let refused = |error| CmdError::from(&error);
        if let Some(zone) = &self.time_zone {
            time_date.set_time_zone(zone).await.map_err(refused)?;
        }
        if let Some(on) = self.ntp {
            time_date.set_network_time(on).await.map_err(refused)?;
        }
        if let Some(distance) = self.turn_clock {
            time_date.turn_clock(distance).await.map_err(refused)?;
        }
        if let Some(on) = self.windows_time {
            time_date
                .keep_hardware_clock_local(on)
                .await
                .map_err(refused)?;
        }
        Ok(())
    }

    pub(super) async fn applied(
        mut self,
        time_date: TimeDate,
        entries: Vec<ClockEntry>,
        reply: Reply,
    ) -> Settled {
        let mut outcome = self.time_applied(&time_date).await;
        let time_settings = if self.changes_time() {
            time_date.settings().await.ok()
        } else {
            None
        };
        let mut locale = None;
        if outcome.is_ok()
            && let Some(wanted) = self.locale.take()
        {
            match locale_set(&time_date, wanted).await {
                Ok(set) => locale = Some(set),
                Err(error) => outcome = Err(error),
            }
        }
        let answer = match (outcome, self.keyboard_for) {
            (Ok(()), Some(language)) => Ok(keyboard_offer(language).await),
            (Ok(()), None) => Ok(json!({})),
            (Err(error), _) => Err(error),
        };
        Settled {
            reply,
            entries,
            time_settings,
            locale,
            answer,
        }
    }
}

pub(super) struct Settled {
    pub reply: Reply,
    pub entries: Vec<ClockEntry>,
    pub time_settings: Option<TimeSettings>,
    pub locale: Option<ShownLocale>,
    pub answer: Result<Value, CmdError>,
}

pub(super) fn internal(error: &JoinError) -> CmdError {
    CmdError::new(INTERNAL, error.to_string())
}

fn locale_refusal(error: &LocaleFailure) -> CmdError {
    match error {
        LocaleFailure::NotListed(_) => CmdError::not_found(error.to_string()),
        LocaleFailure::Root(failure) if failure.is_not_set_up() => {
            CmdError::unavailable(error.to_string())
        }
        LocaleFailure::Root(_) => CmdError::new(FAILED, error.to_string()),
    }
}

async fn locale_set(time_date: &TimeDate, wanted: WantedLocale) -> Result<ShownLocale, CmdError> {
    let wanted = task::spawn_blocking(move || {
        locales::made_by_root(&locales::root_socket_path(), &wanted).map(|()| wanted)
    })
    .await
    .map_err(|error| internal(&error))?
    .map_err(|error| locale_refusal(&error))?;
    locales::set_through_localed(&time_date.bus(), &wanted)
        .await
        .map_err(|error| CmdError::from(&error))?;
    task::spawn_blocking(ShownLocale::read)
        .await
        .map_err(|error| internal(&error))
}

async fn keyboard_offer(language: String) -> Value {
    let offer = task::spawn_blocking(move || {
        let language = Language::of(&language, &mut LocaleSources::installed())?;
        let facts = language.facts();
        let layouts = keyboards::typing(&facts.language_code, language.country_code());
        (!layouts.is_empty())
            .then(|| json!({"keyboard": {"language": facts.language, "layouts": layouts}}))
    });
    offer.await.ok().flatten().unwrap_or_else(|| json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(args: &Value) -> Result<(SystemChange, Vec<ClockEntry>), CmdError> {
        let locale = SystemLocale {
            language: "en_US.UTF-8".to_string(),
            formats: "en_US.UTF-8".to_string(),
            language_list: None,
        };
        asked::<Change>(args)?.split("Asia/Kolkata", &locale, Some(&Places::read()))
    }

    #[test]
    fn a_city_in_your_own_zone_changes_nothing_that_asks_for_a_password() {
        let (system, entries) = split(&json!({"city": "IN.16 Nashik"})).unwrap();
        assert!(system.is_empty());
        assert_eq!(entries.len(), 1);
        let (system, _) = split(&json!({"city": "DE.16 Berlin"})).unwrap();
        assert_eq!(system.time_zone.as_deref(), Some("Europe/Berlin"));
        let places = Places::read();
        let change: Change = asked(&json!({"city": "IN.16 Nashik"})).unwrap();
        let (system, _) = change
            .split("Asia/Calcutta", &SystemLocale::default(), Some(&places))
            .unwrap();
        assert!(system.is_empty());
        let (system, _) = split(&json!({"city": "UTC"})).unwrap();
        assert_eq!(system.time_zone.as_deref(), Some("UTC"));
    }

    #[test]
    fn a_change_of_your_own_settings_leaves_the_system_alone() {
        let (system, entries) = split(&json!({"hours24": false, "week_start": "sunday"})).unwrap();
        assert!(system.is_empty());
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn what_is_unknown_is_refused_before_anything_changes() {
        assert!(split(&json!({"city": "XX.1 Atlantis"})).is_err());
        assert!(split(&json!({"week_start": "someday"})).is_err());
        assert!(split(&json!({"time_zone": "Asia/Tokyo"})).is_err());
    }

    #[test]
    fn empty_formats_are_the_languages_own() {
        let (system, _) = split(&json!({"language": "de_DE.UTF-8", "formats": ""})).unwrap();
        assert_eq!(
            system.locale,
            Some(WantedLocale {
                language: "de_DE.UTF-8".to_string(),
                formats: "de_DE.UTF-8".to_string(),
                replaces_language_list: false,
            })
        );
    }
}
