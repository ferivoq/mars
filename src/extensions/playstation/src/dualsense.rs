use std::path::PathBuf;
use std::time::Duration;

use mars_ext_accessory::Accessory;
use mars_ext_accessory::Link;
use mars_ext_accessory::NeverSent;
use mars_ext_accessory::Refused;
use serde_json::Value;
use tokio::time::Instant;

use super::colour::Colour;
use super::colour::Rgb;
use super::idle::Idle;
use super::look::Bus;
use super::look::Look;
use super::pad::Heard;
use super::pad::Models;
use super::pad::Order;
use super::pad::Pad;
use super::rainbow;
use super::saved;
use super::settings::Settings;
use super::users::User;

mod changes;
mod view;

const THEME: &str = "theme";
const USERS: &str = "bluetooth-controllers";
const SETTLES_FOR: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Colour,
    Brightness,
    Player,
    PlayerBrightness,
    Vibration,
    TurnOff,
}

impl Control {
    const ALL: [Control; 6] = [
        Control::Colour,
        Control::Brightness,
        Control::Player,
        Control::PlayerBrightness,
        Control::Vibration,
        Control::TurnOff,
    ];

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Control::Colour => "colour",
            Control::Brightness => "brightness",
            Control::Player => "player",
            Control::PlayerBrightness => "player_brightness",
            Control::Vibration => "vibration",
            Control::TurnOff => "turn_off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Change(Settings, Option<Rgb>),
    PutBack(Settings, Option<Rgb>),
    Roll,
    Feel,
    TurnOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PutBack {
    No,
    At(Instant),
    Now,
}

#[derive(Debug)]
struct Present {
    bus: Bus,
    address: String,
    file: PathBuf,
    user: Option<User>,
    put_back: PutBack,
    step_at: Instant,
    roll: bool,
    feel: bool,
    turn_off: bool,
    idle: Idle,
}

pub(super) struct DualSense {
    link: Link,
    theme: Option<Rgb>,
    users: Value,
    settings: Settings,
    chosen: bool,
    present: Option<Present>,
}

impl DualSense {
    fn turns_off(&self) -> bool {
        self.settings.turn_off.minutes().is_some()
    }

    fn given_for(&self, settings: Settings) -> Option<Rgb> {
        match settings.colour {
            Colour::Rainbow => Some(rainbow::now()),
            _ => self.theme,
        }
    }

    fn steps_at(&self) -> Option<Instant> {
        let present = self.present.as_ref()?;
        let cycles = self.chosen
            && self.settings.colour == Colour::Rainbow
            && self.settings.brightness > 0
            && present.user.is_none()
            && present.put_back == PutBack::No;
        cycles.then_some(present.step_at)
    }

    fn users_told(&mut self, users: &Value) {
        self.users = users.clone();
        let Some(present) = self.present.as_mut() else {
            return;
        };
        let user = User::told(users, &present.address);
        if user.is_none() && present.user.is_some() && self.chosen {
            present.put_back = PutBack::Now;
        }
        present.user = user;
    }

    fn theme_told(&mut self, value: &Value) {
        let accent = value["colors"]["accent"].as_str().and_then(Rgb::from_hex);
        if accent.is_none() || accent == self.theme {
            return;
        }
        self.theme = accent;
        let changed = self.settings.colour == Colour::Theme;
        if let Some(present) = self.present.as_mut()
            && self.chosen
            && changed
            && present.put_back == PutBack::No
        {
            present.put_back = PutBack::Now;
        }
    }
}

impl Accessory for DualSense {
    type Transport = Pad;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Models = Models(&["054C:0CE6", "054C:0DF2"]);
    const TOPIC: &'static str = "controllers";

    fn of_product(_product: &str) -> DualSense {
        DualSense {
            link: Link::Trying { retries_made: 0 },
            theme: None,
            users: Value::Null,
            settings: Settings::default(),
            chosen: false,
            present: None,
        }
    }

    fn services_read(&mut self, _uuids: &[String]) {}

    fn told(&mut self, topic: &str, value: &Value) {
        match topic {
            THEME => self.theme_told(value),
            USERS => self.users_told(value),
            _ => {}
        }
    }

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.present = None;
    }

    fn received(&mut self, heard: &Heard) {
        let now = Instant::now();
        match heard {
            Heard::Present {
                bus,
                address,
                file,
                saved,
            } => {
                self.settings = saved.unwrap_or_default();
                self.chosen = saved.is_some();
                self.link = Link::Ready;
                let put_back = if self.chosen {
                    PutBack::At(now + SETTLES_FOR)
                } else {
                    PutBack::No
                };
                self.present = Some(Present {
                    bus: *bus,
                    address: address.clone(),
                    file: file.clone(),
                    user: User::told(&self.users, address),
                    put_back,
                    step_at: now,
                    roll: false,
                    feel: false,
                    turn_off: false,
                    idle: Idle::starting(now),
                });
            }
            Heard::Felt(sample) => {
                let turn_off = self.settings.turn_off;
                if let Some(present) = self.present.as_mut() {
                    present.idle.felt(*sample, now);
                    present.turn_off = present.idle.is_over(turn_off, now);
                }
            }
            Heard::Gone => {}
        }
    }

    fn wake_at(&self) -> Option<Instant> {
        let present = self.present.as_ref()?;
        let feels = present.bus == Bus::Bluetooth && self.turns_off();
        let feel_at = feels.then_some(present.idle.feel_at);
        let put_back_at = match present.put_back {
            PutBack::At(at) => Some(at),
            PutBack::No | PutBack::Now => None,
        };
        [put_back_at, feel_at, self.steps_at()]
            .into_iter()
            .flatten()
            .min()
    }

    fn woke(&mut self, now: Instant) {
        let feels = self.turns_off();
        let steps = self.steps_at().is_some_and(|at| at <= now);
        let Some(present) = self.present.as_mut() else {
            return;
        };
        if matches!(present.put_back, PutBack::At(at) if at <= now) {
            present.put_back = PutBack::Now;
        }
        if steps {
            present.put_back = PutBack::Now;
        }
        if feels && present.bus == Bus::Bluetooth && present.idle.feel_at <= now {
            present.idle.asked(now);
            present.feel = true;
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let Some(present) = self.present.as_ref() else {
            return Vec::new();
        };
        let put_back = present.put_back == PutBack::Now && present.user.is_none();
        let asked = [
            put_back.then_some(Request::PutBack(
                self.settings,
                self.given_for(self.settings),
            )),
            (present.roll && present.user.is_none()).then_some(Request::Roll),
            present.feel.then_some(Request::Feel),
            present.turn_off.then_some(Request::TurnOff),
        ];
        asked.into_iter().flatten().collect()
    }

    fn ask_no_more(&mut self) {
        if let Some(present) = self.present.as_mut() {
            if present.put_back == PutBack::Now {
                present.put_back = PutBack::No;
                present.step_at = Instant::now() + rainbow::STEP;
            }
            present.roll = false;
            present.feel = false;
            present.turn_off = false;
        }
    }

    fn control(word: &str) -> Option<Control> {
        let mut controls = Control::ALL.into_iter();
        controls.find(|control| control.word() == word)
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        let present = self.present.as_ref().ok_or(Refused::NotReady)?;
        if present.user.is_some() {
            return Err(Refused::NotWhile("another app is using the controller"));
        }
        let settings = changes::changed(self.settings, control, value)?;
        Ok(Request::Change(settings, self.given_for(settings)))
    }

    fn framed(request: Request) -> Result<Order, NeverSent> {
        Ok(match request {
            Request::Change(settings, theme) | Request::PutBack(settings, theme) => {
                Order::Look(Look::of(settings, theme))
            }
            Request::Roll => Order::Roll,
            Request::Feel => Order::Feel,
            Request::TurnOff => Order::TurnOff,
        })
    }

    fn never_sent(order: &Order) -> bool {
        match order {
            Order::Look(look) => !look.is_only_lights_and_strength(),
            Order::Roll | Order::Feel | Order::TurnOff => false,
        }
    }

    fn sent(&mut self, request: Request) {
        let Some(present) = self.present.as_mut() else {
            return;
        };
        if let Request::Change(..) | Request::PutBack(..) = request {
            present.step_at = Instant::now() + rainbow::STEP;
        }
        match request {
            Request::Change(settings, _) => {
                present.roll |= settings.vibration != self.settings.vibration;
                self.settings = settings;
                self.chosen = true;
                present.put_back = PutBack::No;
                present.idle.used(Instant::now());
                if let Err(error) = saved::write(&present.file, settings) {
                    log::warn!("saving the controller's settings: {error}");
                }
            }
            Request::PutBack(..) => present.put_back = PutBack::No,
            Request::Roll => present.roll = false,
            Request::Feel => present.feel = false,
            Request::TurnOff => {
                present.turn_off = false;
                present.idle.used(Instant::now());
            }
        }
    }

    fn view(&self) -> Value {
        self.entry()
    }
}

#[cfg(test)]
mod tests;
