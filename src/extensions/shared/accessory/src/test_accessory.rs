use std::time::Duration;

use serde_json::Value;
use serde_json::json;
use tokio::time::Instant;

use super::Accessory;
use super::Deframer;
use super::Link;
use super::NeverSent;
use super::Refused;
use super::SERIAL_PORT_SERVICE;
use super::Services;
use super::Socket;
use super::Taken;

pub(crate) const UNSUPPORTED_UUID: &str = "11111111-0000-4000-8000-000000000000";
const VENDOR_SERVICE: &str = "22222222-0000-4000-8000-000000000000";
pub(crate) const BURN_FRAME: &[u8] = b"burn\n";
pub(crate) const VOLUME_MAX: u8 = 10;
pub(crate) const NAP: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Level(u8),
    Quiet,
    Nap,
    Sulk,
    Other,
}

#[derive(Default)]
pub(crate) struct Lines {
    unread: Vec<u8>,
}

impl Deframer for Lines {
    fn received(&mut self, bytes: &[u8]) {
        self.unread.extend_from_slice(bytes);
    }
}

impl Iterator for Lines {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        let end = self.unread.iter().position(|&byte| byte == b'\n')?;
        let line: Vec<u8> = self.unread.drain(..=end).collect();
        let text = String::from_utf8_lossy(&line[..end]);
        Some(match text.split_once(' ') {
            Some(("level", level)) => level.parse().map_or(Line::Other, Line::Level),
            None if text == "quiet" => Line::Quiet,
            None if text == "nap" => Line::Nap,
            None if text == "sulk" => Line::Sulk,
            _ => Line::Other,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Volume,
    Burn,
    Jam,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Greet,
    AskVolume,
    SetVolume(u8),
    RingStart,
    RingStop,
    Burn,
    Jam,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one thing a test accessory was told or owes"
)]
pub(crate) struct TestAccessory {
    link: Link,
    greeted: bool,
    level: Option<u8>,
    volume: Option<u8>,
    volume_to_ask: bool,
    ringing: bool,
    waking: Option<Instant>,
    sulking: bool,
    uuids_read: usize,
    mood: Option<String>,
}

impl TestAccessory {
    fn ready(&self) -> Result<(), Refused> {
        match self.link {
            Link::Ready => Ok(()),
            Link::Unsupported => Err(Refused::UnsupportedModel),
            Link::Trying { .. }
            | Link::Waiting { .. }
            | Link::Disconnected
            | Link::NeedsSetup
            | Link::Failed => Err(Refused::NotReady),
        }
    }
}

impl Accessory for TestAccessory {
    type Transport = Socket<Lines>;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Services = Services::named(
        &[VENDOR_SERVICE, SERIAL_PORT_SERVICE],
        "/test/accessory/profile",
    );
    const TOPIC: &'static str = "test_accessories";

    fn of_product(_product: &str) -> TestAccessory {
        TestAccessory {
            link: Link::Trying { retries_made: 0 },
            greeted: false,
            level: None,
            volume: None,
            volume_to_ask: false,
            ringing: false,
            waking: None,
            sulking: false,
            uuids_read: 0,
            mood: None,
        }
    }

    fn services_read(&mut self, uuids: &[String]) {
        self.uuids_read = uuids.len();
        if uuids.iter().any(|uuid| uuid == UNSUPPORTED_UUID) {
            self.link = Link::Unsupported;
        }
    }

    fn told(&mut self, topic: &str, value: &Value) {
        if topic == "mood" {
            self.mood = value.as_str().map(str::to_string);
            self.greeted = false;
        }
    }

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.greeted = false;
        self.level = None;
        self.volume = None;
        self.volume_to_ask = false;
        self.ringing = false;
        self.waking = None;
    }

    fn received(&mut self, message: &Line) {
        match message {
            Line::Level(level) => {
                self.level = Some(*level);
                self.link = Link::Ready;
            }
            Line::Quiet => self.ringing = false,
            Line::Nap => self.waking = Some(Instant::now() + NAP),
            Line::Sulk => self.sulking = true,
            Line::Other => {}
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let greeting = (!self.greeted).then_some(Request::Greet);
        let volume = self.volume_to_ask.then_some(Request::AskVolume);
        greeting.into_iter().chain(volume).collect()
    }

    fn ask_no_more(&mut self) {
        self.greeted = true;
        self.volume_to_ask = false;
    }

    fn wake_at(&self) -> Option<Instant> {
        self.waking
    }

    fn woke(&mut self, now: Instant) {
        self.waking = None;
        if self.sulking {
            self.sulking = false;
            self.link_lost(now);
        } else {
            self.greeted = false;
        }
    }

    fn control(word: &str) -> Option<Control> {
        match word {
            "volume" => Some(Control::Volume),
            "burn" => Some(Control::Burn),
            "jam" => Some(Control::Jam),
            "later" => Some(Control::Later),
            _ => None,
        }
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        self.ready()?;
        match control {
            Control::Volume => {
                let volume = value.as_u64().and_then(|volume| u8::try_from(volume).ok());
                volume
                    .filter(|volume| *volume <= VOLUME_MAX)
                    .map(Request::SetVolume)
                    .ok_or_else(|| Refused::BadValue {
                        control: "volume",
                        takes: format!("a level from 0 to {VOLUME_MAX}"),
                    })
            }
            Control::Burn => Ok(Request::Burn),
            Control::Jam | Control::Later => Ok(Request::Jam),
        }
    }

    fn take_set(&mut self, control: Control, value: &Value) -> Result<Taken<Request>, Refused> {
        if control == Control::Later {
            self.ready()?;
            self.volume_to_ask = true;
            return Ok(Taken::Held);
        }
        self.set_request(control, value).map(Taken::Write)
    }

    fn ring_request(&self, on: bool) -> Result<Request, Refused> {
        self.ready()?;
        Ok(if on {
            Request::RingStart
        } else {
            Request::RingStop
        })
    }

    fn framed(request: Request) -> Result<Vec<u8>, NeverSent> {
        match request {
            Request::Greet => Ok(b"hello\n".to_vec()),
            Request::AskVolume => Ok(b"volume?\n".to_vec()),
            Request::SetVolume(volume) => Ok(format!("volume {volume}\n").into_bytes()),
            Request::RingStart => Ok(b"ring on\n".to_vec()),
            Request::RingStop => Ok(b"ring off\n".to_vec()),
            Request::Burn => Ok(BURN_FRAME.to_vec()),
            Request::Jam => Err(NeverSent("no frame can carry a jam".into())),
        }
    }

    fn never_sent(frame: &[u8]) -> bool {
        frame == BURN_FRAME
    }

    fn sent(&mut self, request: Request) {
        match request {
            Request::Greet => self.greeted = true,
            Request::AskVolume => self.volume_to_ask = false,
            Request::SetVolume(volume) => {
                self.volume = Some(volume);
                self.volume_to_ask = true;
            }
            Request::RingStart => self.ringing = true,
            Request::RingStop => self.ringing = false,
            Request::Burn | Request::Jam => {}
        }
    }

    fn view(&self) -> Value {
        json!({
            "link": self.link.word(),
            "level": self.level,
            "volume": self.volume,
            "ringing": self.ringing,
            "uuids_read": self.uuids_read,
            "mood": self.mood,
        })
    }
}
