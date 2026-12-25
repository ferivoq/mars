use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::Select;
use futures_util::stream::select;
use jiff::SignedDuration;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;
use tokio::fs;
use zbus::Connection;
use zbus::MatchRule;
use zbus::MessageStream;
use zbus::message::Type as MessageType;
use zbus::zvariant::DynamicType;

use super::last_check;
use crate::util::bus_call;
use crate::util::bus_call::Call;
use crate::util::bus_call::CallError;
use crate::util::bus_call::Target;
use crate::util::objmgr;
use crate::util::objmgr::PROPERTIES;
use crate::util::permission;
use crate::util::system_root;

const SERVICE: &str = "org.freedesktop.timedate1";
const PATH: &str = "/org/freedesktop/timedate1";
const TIMEDATE: Target<'static> = Target {
    service: SERVICE,
    path: PATH,
    interface: SERVICE,
};
const SET_TIME_ZONE: TimeChange = TimeChange {
    method: "SetTimezone",
    action: "org.freedesktop.timedate1.set-timezone",
};
const SET_NETWORK_TIME: TimeChange = TimeChange {
    method: "SetNTP",
    action: "org.freedesktop.timedate1.set-ntp",
};
const SET_TIME: TimeChange = TimeChange {
    method: "SetTime",
    action: "org.freedesktop.timedate1.set-time",
};
const SET_HARDWARE_CLOCK: TimeChange = TimeChange {
    method: "SetLocalRTC",
    action: "org.freedesktop.timedate1.set-local-rtc",
};
const LOCAL_TIME: &str = "etc/localtime";
const ZONE_FOLDER_END: &str = "zoneinfo/";
const MAY_ASK_PASSWORD: bool = true;
const PASSWORD_ANSWERED_WITHIN: Duration = Duration::from_mins(2);
const RELATIVE_TO_NOW: bool = true;
const TAKE_THE_SYSTEMS_TIME: bool = false;
const QUEUED_SIGNALS: usize = 16;

struct TimeChange {
    method: &'static str,
    action: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NetworkTime {
    pub on: bool,
    pub available: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TimeSettings {
    pub time_zone: String,
    pub network_time: NetworkTime,
    pub hardware_clock_is_local: bool,
}

#[derive(Clone)]
pub(super) struct TimeDate {
    connection: Connection,
}

impl TimeDate {
    pub(super) async fn connect() -> zbus::Result<TimeDate> {
        Ok(TimeDate {
            connection: objmgr::system_bus().await?,
        })
    }

    pub(super) fn bus(&self) -> Connection {
        self.connection.clone()
    }

    async fn proxy(&self) -> zbus::Result<zbus::Proxy<'static>> {
        objmgr::plain(&self.connection, SERVICE, PATH, SERVICE).await
    }

    pub(super) async fn settings(&self) -> zbus::Result<TimeSettings> {
        let proxy = self.proxy().await?;
        Ok(TimeSettings {
            time_zone: proxy.get_property("Timezone").await?,
            network_time: NetworkTime {
                on: proxy.get_property("NTP").await?,
                available: proxy.get_property("CanNTP").await?,
            },
            hardware_clock_is_local: proxy.get_property("LocalRTC").await?,
        })
    }

    async fn changed<Body>(&self, change: &TimeChange, body: &Body) -> Result<(), CallError>
    where
        Body: Serialize + DynamicType,
    {
        permission::granted(&self.connection, change.action, PASSWORD_ANSWERED_WITHIN).await?;
        let call = Call::may_ask_password(change.method, PASSWORD_ANSWERED_WITHIN);
        bus_call::answered(&self.connection, &TIMEDATE, &call, body).await
    }

    pub(super) async fn set_time_zone(&self, zone: &str) -> Result<(), CallError> {
        self.changed(&SET_TIME_ZONE, &(zone, MAY_ASK_PASSWORD))
            .await
    }

    pub(super) async fn set_network_time(&self, on: bool) -> Result<(), CallError> {
        self.changed(&SET_NETWORK_TIME, &(on, MAY_ASK_PASSWORD))
            .await
    }

    pub(super) async fn turn_clock(&self, distance: SignedDuration) -> Result<(), CallError> {
        let microseconds = i64::try_from(distance.as_micros()).unwrap_or(i64::MAX);
        let body = (microseconds, RELATIVE_TO_NOW, MAY_ASK_PASSWORD);
        self.changed(&SET_TIME, &body).await
    }

    pub(super) async fn keep_hardware_clock_local(&self, local: bool) -> Result<(), CallError> {
        let body = (local, TAKE_THE_SYSTEMS_TIME, MAY_ASK_PASSWORD);
        self.changed(&SET_HARDWARE_CLOCK, &body).await
    }

    pub(super) async fn news(&self) -> zbus::Result<TimeNews> {
        Ok(TimeNews {
            changes: select(
                changes_of(&self.connection, SERVICE, PATH).await?,
                changes_of(&self.connection, last_check::SERVICE, last_check::PATH).await?,
            ),
        })
    }
}

pub(super) async fn local_time_zone() -> Option<String> {
    let target = fs::read_link(system_root().join(LOCAL_TIME)).await.ok()?;
    let (_, zone) = target.to_str()?.split_once(ZONE_FOLDER_END)?;
    Some(zone.to_string())
}

#[must_use]
pub(super) fn distance_to(
    minutes_on_the_clock: i32,
    time_zone: &str,
    now: Timestamp,
) -> SignedDuration {
    let turned = SignedDuration::from_mins(minutes_on_the_clock.into());
    let zone = TimeZone::get(time_zone).unwrap_or(TimeZone::UTC);
    zone.to_datetime(now)
        .checked_add(turned)
        .and_then(|shown| shown.to_zoned(zone))
        .map_or(turned, |wanted| wanted.timestamp().duration_since(now))
}

#[must_use]
pub(super) fn city_in(time_zone: &str) -> String {
    let (_, city) = time_zone.rsplit_once('/').unwrap_or(("", time_zone));
    city.replace('_', " ")
}

pub(super) struct TimeNews {
    changes: Select<MessageStream, MessageStream>,
}

impl TimeNews {
    pub(super) async fn next(&mut self) -> Option<()> {
        self.changes.next().await.map(|_changed| ())
    }
}

async fn changes_of(
    connection: &Connection,
    service: &'static str,
    path: &'static str,
) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(service)?
        .path(path)?
        .interface(PROPERTIES)?
        .member("PropertiesChanged")?
        .build();
    MessageStream::for_match_rule(rule, connection, Some(QUEUED_SIGNALS)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_lands_on_the_time_it_shows_across_a_daylight_saving_change() {
        let noon_before: Timestamp = "2026-03-28T11:00:00Z".parse().unwrap();
        let two_days = 2 * 24 * 60;
        let hours = |zone: &str| distance_to(two_days, zone, noon_before).as_hours();
        assert_eq!(hours("Europe/Berlin"), 47);
        assert_eq!(hours("Asia/Kolkata"), 48);
        assert_eq!(hours("Nowhere/Known"), 48);
    }

    #[test]
    fn a_zone_is_named_after_its_city() {
        assert_eq!(city_in("Asia/Kolkata"), "Kolkata");
        assert_eq!(city_in("America/Argentina/Buenos_Aires"), "Buenos Aires");
        assert_eq!(city_in("UTC"), "UTC");
    }
}
