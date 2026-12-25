use std::sync::Arc;

use jiff::Timestamp;
use mars_places::City;
use mars_places::Tables;
use serde_json::Value;
use serde_json::json;
use tokio::task;

use super::change;
use super::cities;
use super::cities::Home;
use super::cities::Places;
use super::languages::Languages;
use super::last_check;
use super::locale_source::LocaleSources;
use super::locales;
use super::shown_locale::ShownLocale;
use super::time_date::TimeDate;
use super::time_date::TimeNews;
use super::time_date::TimeSettings;
use super::windows_found;
use crate::mailbox::CmdError;
use crate::util::heap;

#[derive(Default)]
pub(super) struct Page {
    places: Option<Arc<Places>>,
    languages: Option<Arc<Languages>>,
    pub time_settings: Option<TimeSettings>,
    pub last_check: Option<Timestamp>,
    pub windows_found: bool,
    pub news: Option<TimeNews>,
}

pub(super) struct Standing<'current> {
    pub time_zone: &'current str,
    pub city: Option<&'current str>,
    pub locale: &'current ShownLocale,
}

impl Page {
    pub(super) async fn open(&mut self, time_date: Option<&TimeDate>) {
        self.places().await;
        self.windows_found = task::spawn_blocking(windows_found::on_an_inside_disk)
            .await
            .unwrap_or_default();
        if let Some(time_date) = time_date {
            self.news = match time_date.news().await {
                Ok(news) => Some(news),
                Err(error) => {
                    log::warn!("region: not following the clock's settings: {error}");
                    None
                }
            };
            self.reread(time_date).await;
        }
    }

    pub(super) async fn reread(&mut self, time_date: &TimeDate) {
        match time_date.settings().await {
            Ok(settings) => self.time_settings = Some(settings),
            Err(error) => log::warn!("region: timedate1: {error}"),
        }
        self.last_check = last_check::last_check(&time_date.bus()).await;
    }

    pub(super) fn close(&mut self) {
        *self = Page::default();
        heap::give_back_free_memory();
    }

    pub(super) async fn places(&mut self) -> Option<Arc<Places>> {
        if self.places.is_none() {
            self.places = task::spawn_blocking(|| Arc::new(Places::read())).await.ok();
        }
        self.places.clone()
    }

    async fn languages(&mut self) -> Option<Arc<Languages>> {
        if self.languages.is_none() {
            self.languages = task::spawn_blocking(|| {
                let listed =
                    Languages::listed(&locales::with_a_language(), LocaleSources::installed());
                Arc::new(listed)
            })
            .await
            .ok();
        }
        self.languages.clone()
    }

    #[must_use]
    pub(super) fn shown(&self, standing: &Standing<'_>) -> Value {
        let home = self.places.as_deref().and_then(|places| {
            let city = places.home_city(standing.time_zone, standing.city)?;
            Some(json!({
                "id": cities::id_of(city),
                "name": city.name(),
                "country": places.tables.country_name(city.country_code()),
                "latitude": city.latitude,
                "longitude": city.longitude,
            }))
        });
        let settings = self.time_settings.as_ref();
        json!({
            "city": home,
            "offset": cities::offset_minutes(standing.time_zone, Timestamp::now()),
            "ntp": settings.map(|settings| settings.network_time.on),
            "ntp_available": settings.map(|settings| settings.network_time.available),
            "last_check": self.last_check.map(Timestamp::as_second),
            "windows_found": self.windows_found,
            "windows_time": settings.map(|settings| settings.hardware_clock_is_local),
            "language": standing.locale.language(),
            "formats": standing.locale.formats(self.places.as_deref().map(|places| &places.tables)),
            "waits_for_sign_out": standing.locale.waits_for_sign_out(),
        })
    }

    pub(super) async fn cities(&mut self, query: String, standing: &Standing<'_>) -> Option<Value> {
        let rows = self
            .with_home(standing, move |tables, home| {
                cities::found(tables, &query, home)
            })
            .await?;
        Some(json!({ "cities": rows }))
    }

    pub(super) async fn city_at(
        &mut self,
        latitude: f32,
        longitude: f32,
        standing: &Standing<'_>,
    ) -> Option<Value> {
        let row = self
            .with_home(standing, move |tables, home| {
                cities::row(tables.city_near(latitude, longitude)?, tables, home)
            })
            .await?;
        Some(json!({ "city": row }))
    }

    async fn with_home<R: Send + 'static>(
        &mut self,
        standing: &Standing<'_>,
        look: impl FnOnce(&Tables, &Home<'_>) -> R + Send + 'static,
    ) -> Option<R> {
        let places = self.places().await?;
        let zone = standing.time_zone.to_string();
        let chosen = standing.city.map(str::to_string);
        task::spawn_blocking(move || {
            let home = Home {
                zone: &zone,
                city: places.home_city(&zone, chosen.as_deref()),
                now: Timestamp::now(),
            };
            look(&places.tables, &home)
        })
        .await
        .ok()
    }

    pub(super) async fn languages_named(
        &mut self,
        query: &str,
        standing: &Standing<'_>,
    ) -> Option<Value> {
        let languages = self.languages().await?;
        let places = self.places().await?;
        let home = places
            .home_city(standing.time_zone, standing.city)
            .map(City::country_code)
            .and_then(|code| places.tables.country(code));
        Some(json!({ "languages": languages.named(query, home, &places.tables) }))
    }

    pub(super) async fn countries_named(
        &mut self,
        query: &str,
        standing: &Standing<'_>,
    ) -> Option<Value> {
        let languages = self.languages().await?;
        let places = self.places().await?;
        let language = &standing.locale.chosen.language;
        Some(json!({ "countries": languages.countries_named(query, language, &places.tables) }))
    }
}

pub(super) fn unreadable() -> CmdError {
    CmdError::new(change::INTERNAL, "the lists could not be read".to_string())
}
