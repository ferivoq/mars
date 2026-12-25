use std::thread;
use std::time::Duration;

use serde_json::Value;
use serde_json::json;

use super::actions::BacklightReading;
use super::actions::Device;
use super::actions::Focus;
use super::actions::MonitorLevel;
use super::actions::MuteChange;
use super::actions::World;
use crate::hub::Hub;
use crate::modules::display;
use crate::modules::display::Backlight;
use crate::modules::display::BacklightError;
use crate::modules::display::NightLightNow;
use crate::modules::hypr::monitor::Monitor;
use crate::modules::hypr::socket;
use crate::util::py;
use crate::util::xdg;

const BRIGHTNESS: &str = "display.brightness";

pub(super) struct Desktop {
    hub: Hub,
    popups_shown: usize,
}

fn reading(light: Result<Option<Backlight>, BacklightError>) -> BacklightReading {
    match light {
        Ok(Some(light)) => BacklightReading::Read(light),
        Ok(None) => BacklightReading::Missing,
        Err(error) => {
            log::warn!("osd: {error}");
            BacklightReading::Unreadable
        }
    }
}

fn kind(device: Device) -> &'static str {
    match device {
        Device::Sink => "sink",
        Device::Source => "source",
    }
}

impl Desktop {
    pub(super) fn new(hub: Hub) -> Desktop {
        Desktop {
            hub,
            popups_shown: 0,
        }
    }

    #[must_use]
    pub(super) fn popups_shown(&self) -> usize {
        self.popups_shown
    }

    fn ask_and_wait(&self, verb: &str, args: Value) -> bool {
        match self.hub.ask(verb, args).blocking_recv() {
            Ok(Ok(_)) => true,
            Ok(Err(error)) => {
                log::warn!("osd: {verb}: {} {}", error.code, error.msg);
                false
            }
            Err(_) => {
                log::warn!("osd: {verb}: no answer");
                false
            }
        }
    }

    fn outside_screens(&self) -> Vec<String> {
        let arrangement = self.hub.get("arrangement").unwrap_or_default();
        arrangement["things"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|thing| thing["internal"] == false)
            .filter_map(|thing| thing["connector"].as_str().map(str::to_owned))
            .collect()
    }

    fn focused_screen() -> Option<String> {
        let answer = socket::query_blocking("monitors")
            .inspect_err(|error| log::debug!("osd: which screen has focus: {error}"))
            .ok()?;
        Monitor::all(&answer)
            .into_iter()
            .find(|monitor| monitor.focused)
            .map(|monitor| monitor.name)
    }

    fn now_playing(&self, field: &str) -> String {
        self.hub
            .get("media.now")
            .and_then(|now| now.get(field).and_then(Value::as_str).map(String::from))
            .unwrap_or_default()
    }
}

impl World for Desktop {
    fn level(&mut self, device: Device) -> (f64, bool) {
        let audio = self.hub.get("audio").unwrap_or_default();
        let section = &audio[kind(device)];
        (
            section["volume"].as_f64().unwrap_or(0.0),
            section["muted"].as_bool().unwrap_or(false),
        )
    }

    fn loudest(&mut self, device: Device) -> f64 {
        let audio = self.hub.get("audio").unwrap_or_default();
        let effects = self.hub.get("audio.effects").unwrap_or_default();
        audio[kind(device)]["name"]
            .as_str()
            .and_then(|name| effects["devices"][name]["loudest"].as_f64())
            .unwrap_or(1.0)
    }

    fn nudge(&mut self, device: Device, delta: f64) {
        self.ask_and_wait("audio.nudge", json!({"kind": kind(device), "by": delta}));
    }

    fn set_muted(&mut self, device: Device, change: MuteChange) {
        match change {
            MuteChange::Toggle => {
                self.ask_and_wait("audio.toggle_mute", json!({"kind": kind(device)}));
            }
            MuteChange::To(muted) => {
                self.ask_and_wait("audio.set", json!({"kind": kind(device), "mute": muted}));
            }
        }
    }

    fn backlight(&mut self) -> BacklightReading {
        reading(display::read_first())
    }

    fn keyboard_light(&mut self) -> BacklightReading {
        reading(display::read_keyboard())
    }

    fn brightnessctl(&mut self, args: &[String]) {
        if let Err(error) = display::brightnessctl(args) {
            log::warn!("osd: {error}");
        }
    }

    fn focus(&mut self) -> Focus {
        let outside = self.outside_screens();
        if outside.is_empty() {
            return Focus::Panel;
        }
        match Desktop::focused_screen() {
            Some(screen) if outside.contains(&screen) => Focus::Outside(screen),
            _ => Focus::Panel,
        }
    }

    fn monitor_level(&mut self, screen: &str) -> Option<MonitorLevel> {
        let display = self.hub.get("display")?;
        let monitor = display.get("monitors")?.get(screen)?;
        let max = monitor.get("max")?.as_i64()?;
        let share = monitor.get("level")?.as_f64()?;
        Some(MonitorLevel {
            level: py::round(share * max as f64),
            max,
        })
    }

    fn step_monitor(&mut self, screen: &str, step: &str) -> bool {
        self.ask_and_wait(BRIGHTNESS, json!({"step": step, "screen": screen}))
    }

    fn player(&mut self, command: &str) {
        self.ask_and_wait("media.control", json!({"cmd": command, "debounce": false}));
    }

    fn player_playing(&mut self) -> bool {
        self.now_playing("status") == "Playing"
    }

    fn player_title(&mut self) -> String {
        self.now_playing("raw_title")
    }

    fn night_light(&mut self) -> Option<NightLightNow> {
        NightLightNow::read(&xdg::runtime(), &self.hub)
    }

    fn sleep(&mut self, pause: Duration) {
        thread::sleep(pause);
    }

    fn show(&mut self, popup: Value) {
        self.popups_shown += 1;
        self.hub.emit("osd", "osd.show", popup);
    }

    fn sound(&mut self, event: &str) {
        if !self
            .hub
            .tell("sounds", "sounds.play", json!({"event": event}))
        {
            log::debug!("osd: no sounds module to play {event}");
        }
    }
}
