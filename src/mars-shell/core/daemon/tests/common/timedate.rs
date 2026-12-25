#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the arguments the stand-in for polkit ignores"
)]

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::MutexGuard;

use zbus::Connection;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::OwnedValue;

const LANGUAGE_KEY: &str = "LANG";
const TIMEDATE_PATH: &str = "/org/freedesktop/timedate1";
const TIMESYNC_PATH: &str = "/org/freedesktop/timesync1";
const LOCALED_PATH: &str = "/org/freedesktop/locale1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";

type Subject = (String, HashMap<String, OwnedValue>);
type Verdict = (bool, bool, HashMap<String, String>);

type ServerReply = (
    u32,
    u32,
    u32,
    u32,
    i32,
    u64,
    u64,
    Vec<u8>,
    u64,
    u64,
    u64,
    u64,
    bool,
    u64,
    u64,
);

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.DBus.Error")]
pub enum Refused {
    #[zbus(error)]
    ZBus(zbus::Error),
    AccessDenied(String),
}

#[derive(Clone, Copy)]
struct MayAsk(bool);

#[derive(Default)]
pub struct Told {
    pub calls: Vec<String>,
    pub granted: HashSet<String>,
    pub dismisses: bool,
}

pub struct Clock {
    pub time_zone: String,
    pub network_time: bool,
    pub hardware_clock_is_local: bool,
    pub told: &'static Mutex<Told>,
}

impl Clock {
    fn asked(&self, may_ask: MayAsk, action: &str, call: String) -> Result<(), Refused> {
        let action = format!("org.freedesktop.timedate1.{action}");
        asked(self.told, may_ask, &action, call)
    }
}

fn asked(told: &Mutex<Told>, may_ask: MayAsk, action: &str, call: String) -> Result<(), Refused> {
    let mut told = lock(told);
    if !may_ask.0 || !told.granted.contains(action) {
        return Err(Refused::AccessDenied(format!("{action} wasn't granted")));
    }
    told.calls.push(call);
    Ok(())
}

pub fn lock(told: &Mutex<Told>) -> MutexGuard<'_, Told> {
    told.lock().unwrap()
}

#[zbus::interface(name = "org.freedesktop.timedate1")]
impl Clock {
    #[zbus(property)]
    fn timezone(&self) -> &str {
        &self.time_zone
    }

    #[zbus(property, name = "NTP")]
    fn ntp(&self) -> bool {
        self.network_time
    }

    #[expect(clippy::unused_self, reason = "zbus's interface methods take &self")]
    #[zbus(property, name = "CanNTP")]
    fn can_ntp(&self) -> bool {
        true
    }

    #[zbus(property, name = "LocalRTC")]
    fn local_rtc(&self) -> bool {
        self.hardware_clock_is_local
    }

    #[zbus(name = "SetTimezone")]
    async fn set_timezone_asked(
        &mut self,
        zone: String,
        interactive: bool,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), Refused> {
        self.asked(
            MayAsk(interactive),
            "set-timezone",
            format!("SetTimezone {zone}"),
        )?;
        self.time_zone = zone;
        self.timezone_changed(&emitter).await.map_err(Refused::ZBus)
    }

    #[zbus(name = "SetNTP")]
    fn set_ntp_asked(&mut self, on: bool, interactive: bool) -> Result<(), Refused> {
        self.asked(MayAsk(interactive), "set-ntp", format!("SetNTP {on}"))?;
        self.network_time = on;
        Ok(())
    }

    #[zbus(name = "SetTime")]
    fn set_time_asked(
        &self,
        microseconds: i64,
        relative: bool,
        interactive: bool,
    ) -> Result<(), Refused> {
        self.asked(
            MayAsk(interactive),
            "set-time",
            format!("SetTime {microseconds} {relative}"),
        )
    }

    #[zbus(name = "SetLocalRTC")]
    fn set_local_rtc_asked(
        &mut self,
        local: bool,
        fix_system: bool,
        interactive: bool,
    ) -> Result<(), Refused> {
        self.asked(
            MayAsk(interactive),
            "set-local-rtc",
            format!("SetLocalRTC {local} {fix_system}"),
        )?;
        self.hardware_clock_is_local = local;
        Ok(())
    }
}

struct TimeServers {
    reply_arrived: u64,
}

#[zbus::interface(name = "org.freedesktop.timesync1.Manager")]
impl TimeServers {
    #[zbus(property, name = "NTPMessage")]
    fn ntp_message(&self) -> ServerReply {
        let at = self.reply_arrived;
        (
            0,
            4,
            4,
            2,
            -20,
            0,
            0,
            vec![0; 4],
            at,
            at,
            at,
            at,
            false,
            1,
            0,
        )
    }
}

struct Locale {
    conf: PathBuf,
    told: &'static Mutex<Told>,
}

#[zbus::interface(name = "org.freedesktop.locale1")]
impl Locale {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method its arguments owned"
    )]
    #[zbus(name = "SetLocale")]
    fn set_locale_asked(&self, locale: Vec<String>, interactive: bool) -> Result<(), Refused> {
        asked(
            self.told,
            MayAsk(interactive),
            "org.freedesktop.locale1.set-locale",
            format!("SetLocale {}", locale.join(" ")),
        )?;
        let kept = fs::read_to_string(&self.conf).unwrap();
        let mut merged: BTreeMap<&str, &str> = BTreeMap::new();
        for line in kept.lines().chain(locale.iter().map(String::as_str)) {
            merged.extend(line.split_once('='));
        }
        let language = merged.get(LANGUAGE_KEY).copied();
        merged.retain(|key, value| *key == LANGUAGE_KEY || Some(*value) != language);
        let lines = merged.iter().map(|(key, value)| format!("{key}={value}\n"));
        fs::write(&self.conf, lines.collect::<String>()).unwrap();
        Ok(())
    }
}

struct Authority {
    told: &'static Mutex<Told>,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Authority {
    #[expect(
        clippy::too_many_arguments,
        reason = "polkit's method takes these five"
    )]
    #[zbus(name = "CheckAuthorization")]
    fn check_authorization(
        &self,
        _subject: Subject,
        action: String,
        _details: HashMap<String, String>,
        _flags: u32,
        _cancellation_id: String,
    ) -> Verdict {
        let mut told = lock(self.told);
        let granted = !told.dismisses;
        if granted {
            told.granted.insert(action);
        }
        (granted, false, HashMap::new())
    }
}

pub async fn serve(address: &str, clock: Clock, reply_arrived: u64, conf: PathBuf) -> Connection {
    let told = clock.told;
    zbus::connection::Builder::address(address)
        .unwrap()
        .serve_at(TIMEDATE_PATH, clock)
        .unwrap()
        .serve_at(TIMESYNC_PATH, TimeServers { reply_arrived })
        .unwrap()
        .serve_at(LOCALED_PATH, Locale { conf, told })
        .unwrap()
        .serve_at(AUTHORITY_PATH, Authority { told })
        .unwrap()
        .name("org.freedesktop.PolicyKit1")
        .unwrap()
        .name("org.freedesktop.timedate1")
        .unwrap()
        .name("org.freedesktop.timesync1")
        .unwrap()
        .name("org.freedesktop.locale1")
        .unwrap()
        .build()
        .await
        .unwrap()
}

pub async fn changed_elsewhere(served: &Connection, zone: &str) {
    let clock = served
        .object_server()
        .interface::<_, Clock>(TIMEDATE_PATH)
        .await
        .unwrap();
    clock.get_mut().await.time_zone = zone.to_string();
    let emitter: &SignalEmitter<'_> = clock.signal_emitter();
    clock.get().await.timezone_changed(emitter).await.unwrap();
}
