use std::collections::BTreeMap;

use serde_json::Value;
use serde_json::json;

use crate::Accessory;
use crate::Characteristics;
use crate::Found;
use crate::Gatt;
use crate::Heard;
use crate::Link;
use crate::NeverSent;
use crate::Operation;
use crate::Refused;

pub(super) const TONE: &str = "0000aa33-0000-1000-8000-00805f9b34fb";
pub(super) const LEVEL: &str = "0000aa34-0000-1000-8000-00805f9b34fb";
pub(super) const LAMP: &str = "0000aa35-0000-1000-8000-00805f9b34fb";
pub(super) const UNLISTED: &str = "0000bb00-0000-1000-8000-00805f9b34fb";
const COMPANY: u16 = 0x065a;
const UNSAFE_TONE: u8 = 0xff;
pub(super) const NOT_A_SPEAKER: u8 = 0xee;

#[derive(Clone, Copy, Debug)]
pub(super) enum Control {
    Tone,
    Lamp,
    Blank,
    Burn,
    Stray,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Request {
    ReadTone,
    ReadLevel,
    SetTone(u8),
    SetLamp(u8),
    Blank,
    Stray,
}

pub(super) struct Speaker {
    link: Link,
    found: Vec<Found>,
    tone: Option<u8>,
    level: Option<u8>,
    unread: Vec<&'static str>,
    asked: Vec<&'static str>,
}

pub(super) fn advert(classic: [u8; 6]) -> BTreeMap<u16, Vec<u8>> {
    let data = [&[1, 0][..], &classic[..]].concat();
    BTreeMap::from([(COMPANY, data)])
}

fn is_advert_of(advert: &BTreeMap<u16, Vec<u8>>, classic: [u8; 6]) -> bool {
    let data = advert.get(&COMPANY);
    data.is_some_and(|data| data.get(2..8) == Some(&classic[..]))
}

impl Speaker {
    fn readable(&self, characteristic: &str) -> bool {
        self.found
            .iter()
            .any(|found| found.characteristic == characteristic && found.read)
    }
}

impl Accessory for Speaker {
    type Transport = Gatt;
    type Control = Control;
    type Request = Request;

    const LINKED_BY: Characteristics = Characteristics {
        uuids: &[TONE, LEVEL, LAMP],
        is_advert_of,
    };
    const TOPIC: &'static str = "speakers";

    fn of_product(_product: &str) -> Speaker {
        Speaker {
            link: Link::Trying { retries_made: 0 },
            found: Vec::new(),
            tone: None,
            level: None,
            unread: Vec::new(),
            asked: Vec::new(),
        }
    }

    fn services_read(&mut self, _uuids: &[String]) {}

    fn link(&self) -> Link {
        self.link
    }

    fn set_link(&mut self, link: Link) {
        self.link = link;
    }

    fn forget_the_link(&mut self) {
        self.found.clear();
        self.tone = None;
        self.level = None;
        self.unread.clear();
        self.asked.clear();
    }

    fn received(&mut self, message: &Heard) {
        match message {
            Heard::Present(found) => self.found.clone_from(found),
            Heard::Value {
                characteristic,
                value,
            } => {
                if value.as_slice() == [NOT_A_SPEAKER] {
                    self.link = Link::Unsupported;
                    return;
                }
                if *characteristic == TONE {
                    self.tone = value.first().copied();
                } else if *characteristic == LEVEL {
                    self.level = value.first().copied();
                }
                self.link = Link::Ready;
            }
            Heard::ReadFailed { characteristic } => self.unread.push(*characteristic),
        }
    }

    fn to_ask(&self) -> Vec<Request> {
        let reads = [(TONE, Request::ReadTone), (LEVEL, Request::ReadLevel)];
        let owed = reads.into_iter().filter(|(characteristic, _)| {
            self.readable(characteristic) && !self.asked.contains(characteristic)
        });
        owed.map(|(_, request)| request).collect()
    }

    fn page_shown(&mut self) {
        self.asked.clear();
    }

    fn unsure_of(&mut self, request: Request) {
        if matches!(request, Request::SetTone(_)) {
            self.asked.retain(|asked| *asked != TONE);
        }
    }

    fn ask_no_more(&mut self) {
        self.asked = vec![TONE, LEVEL];
    }

    fn control(word: &str) -> Option<Control> {
        match word {
            "tone" => Some(Control::Tone),
            "lamp" => Some(Control::Lamp),
            "blank" => Some(Control::Blank),
            "burn" => Some(Control::Burn),
            "stray" => Some(Control::Stray),
            _ => None,
        }
    }

    fn set_request(&self, control: Control, value: &Value) -> Result<Request, Refused> {
        if self.link != Link::Ready {
            return Err(Refused::NotReady);
        }
        let byte = value.as_u64().and_then(|byte| u8::try_from(byte).ok());
        let byte = byte.ok_or_else(|| Refused::BadValue {
            control: "tone",
            takes: "a byte".into(),
        })?;
        Ok(match control {
            Control::Tone => Request::SetTone(byte),
            Control::Lamp => Request::SetLamp(byte),
            Control::Blank => Request::Blank,
            Control::Burn => Request::SetTone(UNSAFE_TONE),
            Control::Stray => Request::Stray,
        })
    }

    fn framed(request: Request) -> Result<Operation, NeverSent> {
        let write = |characteristic, value| Operation::Write {
            characteristic,
            value,
        };
        Ok(match request {
            Request::ReadTone => Operation::Read(TONE),
            Request::ReadLevel => Operation::Read(LEVEL),
            Request::SetTone(tone) => write(TONE, vec![tone]),
            Request::SetLamp(lamp) => write(LAMP, vec![lamp]),
            Request::Blank => write(TONE, Vec::new()),
            Request::Stray => write(UNLISTED, vec![1]),
        })
    }

    fn never_sent(frame: &Operation) -> bool {
        matches!(
            frame,
            Operation::Write { characteristic: TONE, value } if value.as_slice() == [UNSAFE_TONE]
        )
    }

    fn sent(&mut self, request: Request) {
        match request {
            Request::ReadTone => self.asked.push(TONE),
            Request::ReadLevel => self.asked.push(LEVEL),
            Request::SetTone(tone) => self.tone = Some(tone),
            Request::SetLamp(_) | Request::Blank | Request::Stray => {}
        }
    }

    fn view(&self) -> Value {
        let present: Vec<Value> = self
            .found
            .iter()
            .map(|found| json!([found.characteristic, found.read, found.write, found.notify]))
            .collect();
        json!({
            "link": self.link.word(),
            "tone": self.tone,
            "level": self.level,
            "present": present,
            "unread": self.unread,
        })
    }
}
