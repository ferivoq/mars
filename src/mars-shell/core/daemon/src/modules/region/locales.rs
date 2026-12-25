use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;
use zbus::Connection;

use crate::util::bus_call;
use crate::util::bus_call::Call;
use crate::util::bus_call::CallError;
use crate::util::bus_call::Target;
use crate::util::permission;
use crate::util::root_socket;
use crate::util::root_socket::RootFailure;
use crate::util::system_root;

const SUPPORTED: &str = "usr/share/i18n/SUPPORTED";
const SET_LOCALE_ACTION: &str = "org.freedesktop.locale1.set-locale";
const LOCALE_CONF: &str = "etc/locale.conf";
const ROOT_SOCKET: &str = "run/mars/locale.sock";
const CHARSET: &str = "UTF-8";
const WITHOUT_LANGUAGE: &str = "C.";
const LANGUAGE_KEY: &str = "LANG";
const LANGUAGE_LIST_KEY: &str = "LANGUAGE";
const FORMAT_KEYS: [&str; 5] = [
    "LC_TIME",
    "LC_NUMERIC",
    "LC_MONETARY",
    "LC_PAPER",
    "LC_MEASUREMENT",
];
const FORMATS_KEY: &str = FORMAT_KEYS[0];
const MADE_WITHIN: Duration = Duration::from_secs(90);
const LOCALED: Target<'static> = Target {
    service: "org.freedesktop.locale1",
    path: "/org/freedesktop/locale1",
    interface: "org.freedesktop.locale1",
};
const MAY_ASK_PASSWORD: bool = true;
const PASSWORD_ANSWERED_WITHIN: Duration = Duration::from_mins(2);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct SystemLocale {
    pub language: String,
    pub formats: String,
    pub language_list: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OldUntilSignOut {
    Language,
    Formats,
}

impl SystemLocale {
    #[must_use]
    pub(super) fn chosen() -> SystemLocale {
        let text = fs::read_to_string(system_root().join(LOCALE_CONF)).unwrap_or_default();
        SystemLocale::from_values(|key| {
            text.lines().find_map(|line| {
                let (name, value) = line.trim().split_once('=')?;
                (name == key).then(|| value.trim().trim_matches('"').to_string())
            })
        })
    }

    #[must_use]
    pub(super) fn of_this_session() -> SystemLocale {
        SystemLocale::from_values(|key| env::var(key).ok())
    }

    fn from_values(value_of: impl Fn(&str) -> Option<String>) -> SystemLocale {
        let language = value_of(LANGUAGE_KEY).unwrap_or_default();
        let formats = value_of(FORMATS_KEY).unwrap_or_else(|| language.clone());
        SystemLocale {
            language,
            formats,
            language_list: value_of(LANGUAGE_LIST_KEY),
        }
    }

    #[must_use]
    pub(super) fn formats_follow_language(&self) -> bool {
        self.formats == self.language
    }

    #[must_use]
    pub(super) fn old_in(&self, session: &SystemLocale) -> Option<OldUntilSignOut> {
        if self.language.is_empty() || session.language.is_empty() {
            None
        } else if !same_locale(&self.language, &session.language) {
            Some(OldUntilSignOut::Language)
        } else if !same_locale(&self.formats, &session.formats) {
            Some(OldUntilSignOut::Formats)
        } else {
            None
        }
    }
}

fn same_locale(one: &str, other: &str) -> bool {
    let plain = |id: &str| id.to_ascii_lowercase().replace('-', "");
    plain(one) == plain(other)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FormatsChoice {
    SameAsLanguage,
    Of(String),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct WantedLocale {
    pub language: String,
    pub formats: String,
    pub replaces_language_list: bool,
}

impl WantedLocale {
    #[must_use]
    pub(super) fn chosen(
        current: &SystemLocale,
        language: Option<String>,
        formats: Option<FormatsChoice>,
    ) -> Option<WantedLocale> {
        if language.is_none() && formats.is_none() {
            return None;
        }
        let followed = current.formats_follow_language();
        let replaces_language_list = language.is_some() && current.language_list.is_some();
        let language = language.unwrap_or_else(|| match &formats {
            Some(FormatsChoice::Of(formats)) if current.language.is_empty() => formats.clone(),
            _ => current.language.clone(),
        });
        let formats = match formats {
            Some(FormatsChoice::Of(formats)) => formats,
            None if !followed => current.formats.clone(),
            Some(FormatsChoice::SameAsLanguage) | None => language.clone(),
        };
        Some(WantedLocale {
            language,
            formats,
            replaces_language_list,
        })
    }

    fn assignments(&self) -> Vec<String> {
        let list = self.replaces_language_list.then_some(LANGUAGE_LIST_KEY);
        let of_language = [LANGUAGE_KEY].into_iter().chain(list);
        let of_formats = FORMAT_KEYS.map(|key| format!("{key}={}", self.formats));
        of_language
            .map(|key| format!("{key}={}", self.language))
            .chain(of_formats)
            .collect()
    }
}

#[derive(Debug, Error)]
pub(super) enum LocaleFailure {
    #[error("{0} isn't a UTF-8 locale this system lists")]
    NotListed(String),
    #[error("the locale helper: {0}")]
    Root(#[from] RootFailure),
}

fn supported() -> Vec<String> {
    let listed = fs::read_to_string(system_root().join(SUPPORTED)).unwrap_or_default();
    listed
        .lines()
        .filter_map(|line| line.trim().split_once(' '))
        .filter(|(_, charset)| *charset == CHARSET)
        .map(|(name, _)| name.to_string())
        .collect()
}

#[must_use]
pub(super) fn with_a_language() -> Vec<String> {
    let mut listed = supported();
    listed.retain(|name| !name.starts_with(WITHOUT_LANGUAGE));
    listed
}

#[must_use]
pub(super) fn root_socket_path() -> PathBuf {
    system_root().join(ROOT_SOCKET)
}

pub(super) fn made_by_root(socket: &Path, wanted: &WantedLocale) -> Result<(), LocaleFailure> {
    let listed = supported();
    for id in [&wanted.language, &wanted.formats] {
        if !listed.contains(id) {
            return Err(LocaleFailure::NotListed(id.clone()));
        }
    }
    let request = format!("{} {}", wanted.language, wanted.formats);
    Ok(root_socket::asked(socket, &request, MADE_WITHIN)?)
}

pub(super) async fn set_through_localed(
    connection: &Connection,
    wanted: &WantedLocale,
) -> Result<(), CallError> {
    permission::granted(connection, SET_LOCALE_ACTION, PASSWORD_ANSWERED_WITHIN).await?;
    let body = (wanted.assignments(), MAY_ASK_PASSWORD);
    let call = Call::may_ask_password("SetLocale", PASSWORD_ANSWERED_WITHIN);
    bus_call::answered(connection, &LOCALED, &call, &body).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(language: &str, formats: &str) -> SystemLocale {
        SystemLocale {
            language: language.to_string(),
            formats: formats.to_string(),
            language_list: None,
        }
    }

    fn wanted(
        current: &SystemLocale,
        language: Option<&str>,
        formats: Option<FormatsChoice>,
    ) -> (String, String) {
        let wanted = WantedLocale::chosen(current, language.map(str::to_string), formats).unwrap();
        (wanted.language, wanted.formats)
    }

    fn german() -> FormatsChoice {
        FormatsChoice::Of("de_DE.UTF-8".to_string())
    }

    #[test]
    fn every_format_is_named_so_none_chosen_before_stays() {
        let same = WantedLocale {
            language: "en_US.UTF-8".into(),
            formats: "en_US.UTF-8".into(),
            replaces_language_list: false,
        };
        assert_eq!(same.assignments().len(), 6);
        assert_eq!(same.assignments()[1], "LC_TIME=en_US.UTF-8");
    }

    #[test]
    fn a_new_language_replaces_the_list_of_languages_an_older_one_left() {
        let listed = SystemLocale {
            language_list: Some("nds_DE:de_DE".to_string()),
            ..locale("nds_DE", "nds_DE")
        };
        let replaces = |language: Option<&str>, formats| {
            WantedLocale::chosen(&listed, language.map(str::to_string), formats)
                .unwrap()
                .assignments()
                .contains(&"LANGUAGE=fr_FR.UTF-8".to_string())
        };
        assert!(replaces(Some("fr_FR.UTF-8"), None));
        assert!(!replaces(None, Some(german())));
    }

    #[test]
    fn a_new_language_brings_its_formats_unless_others_were_chosen() {
        let following = locale("en_US.UTF-8", "en_US.UTF-8");
        assert_eq!(
            wanted(&following, Some("fr_FR.UTF-8"), None),
            ("fr_FR.UTF-8".into(), "fr_FR.UTF-8".into())
        );
        let apart = locale("en_US.UTF-8", "de_DE.UTF-8");
        assert_eq!(
            wanted(&apart, Some("fr_FR.UTF-8"), None),
            ("fr_FR.UTF-8".into(), "de_DE.UTF-8".into())
        );
        assert_eq!(
            wanted(&apart, None, Some(FormatsChoice::SameAsLanguage)),
            ("en_US.UTF-8".into(), "en_US.UTF-8".into())
        );
        assert_eq!(WantedLocale::chosen(&apart, None, None), None);
    }

    #[test]
    fn formats_chosen_without_a_language_become_the_language_too() {
        assert_eq!(
            wanted(&SystemLocale::default(), None, Some(german())),
            ("de_DE.UTF-8".into(), "de_DE.UTF-8".into())
        );
        assert_eq!(
            wanted(&locale("en_US.UTF-8", "en_US.UTF-8"), None, Some(german())),
            ("en_US.UTF-8".into(), "de_DE.UTF-8".into())
        );
    }

    #[test]
    fn a_session_is_old_until_it_has_the_chosen_language_and_formats() {
        let session = locale("en_US.utf8", "en_US.utf8");
        let old = |language: &str, formats: &str| locale(language, formats).old_in(&session);
        assert_eq!(old("en_US.UTF-8", "en_US.UTF-8"), None);
        assert_eq!(
            old("de_DE.UTF-8", "de_DE.UTF-8"),
            Some(OldUntilSignOut::Language)
        );
        assert_eq!(
            old("en_US.UTF-8", "de_DE.UTF-8"),
            Some(OldUntilSignOut::Formats)
        );
        assert_eq!(old("", ""), None);
    }
}
