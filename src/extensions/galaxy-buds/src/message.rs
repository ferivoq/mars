use super::about::Answer;
use super::about::Detail;
use super::choices::NoiseMode;
use super::forbidden;
use super::forbidden::NeverSent;
use super::frame;
use super::frame::Frame;
use super::model::Features;
use super::settings::Setting;
use super::settings::Settings;
use super::settings::Sides;

const ACKNOWLEDGED: u8 = 0x42;
const STATUS: u8 = 0x60;
const EXTENDED_STATUS: u8 = 0x61;
const NOISE_CHANGED: u8 = 0x77;
const RING_START: u8 = 0xa0;
const RING_STOP: u8 = 0xa1;

const PERCENT_MAX: u8 = 100;
const NOT_CONNECTED: u8 = 0;
const CASE_UNKNOWN: u8 = 0;
const LEFT_CHARGING: u8 = 0x10;
const RIGHT_CHARGING: u8 = 0x04;
const CASE_CHARGING: u8 = 0x01;

const BATTERY_IN_STATUS: BatteryAt = BatteryAt {
    left: 1,
    right: 2,
    placement: 5,
    case: 6,
};
const CHARGING_IN_STATUS: usize = 7;
const BATTERY_IN_EXTENDED_STATUS: BatteryAt = BatteryAt {
    left: 2,
    right: 3,
    placement: 6,
    case: 7,
};

struct BatteryAt {
    left: usize,
    right: usize,
    placement: usize,
    case: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Battery {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Charging {
    pub left: bool,
    pub right: bool,
    pub case: bool,
}

impl Charging {
    fn in_status(byte: u8) -> Charging {
        Charging {
            left: byte & LEFT_CHARGING != 0,
            right: byte & RIGHT_CHARGING != 0,
            case: byte & CASE_CHARGING != 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Status {
        battery: Battery,
        charging: Charging,
    },
    ExtendedStatus {
        battery: Battery,
        settings: Settings,
    },
    NoiseChanged(NoiseMode),
    Acknowledged(Setting),
    Answered(Answer),
    RingStopped,
}

impl Heard {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame, features: &Features) -> Option<Heard> {
        let payload = frame.payload.as_slice();
        match frame.id {
            STATUS => status(payload, features),
            EXTENDED_STATUS => extended_status(payload, features),
            NOISE_CHANGED => NoiseMode::from_wire(*payload.first()?).map(Heard::NoiseChanged),
            ACKNOWLEDGED => Setting::acknowledged(payload).map(Heard::Acknowledged),
            RING_STOP => Some(Heard::RingStopped),
            id => Answer::in_message(id, payload).map(Heard::Answered),
        }
    }
}

fn status(payload: &[u8], features: &Features) -> Option<Heard> {
    let charging_byte = payload.get(CHARGING_IN_STATUS).copied();
    let charging = charging_byte.filter(|_| features.charging);
    Some(Heard::Status {
        battery: battery(payload, &BATTERY_IN_STATUS)?,
        charging: charging.map(Charging::in_status).unwrap_or_default(),
    })
}

fn extended_status(payload: &[u8], features: &Features) -> Option<Heard> {
    Some(Heard::ExtendedStatus {
        battery: battery(payload, &BATTERY_IN_EXTENDED_STATUS)?,
        settings: Settings::in_extended_status(payload, features.status)?,
    })
}

fn battery(payload: &[u8], at: &BatteryAt) -> Option<Battery> {
    let placement = Sides::of_nibbles(*payload.get(at.placement)?);
    let case = *payload.get(at.case)?;
    Some(Battery {
        left: bud_percent(*payload.get(at.left)?, placement.left),
        right: bud_percent(*payload.get(at.right)?, placement.right),
        case: (case != CASE_UNKNOWN && case <= PERCENT_MAX).then_some(case),
    })
}

fn bud_percent(percent: u8, placement: u8) -> Option<u8> {
    (placement != NOT_CONNECTED && percent <= PERCENT_MAX).then_some(percent)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Set(Setting),
    Ask(Detail),
    RingStart,
    RingStop,
}

impl Request {
    fn id(self) -> u8 {
        match self {
            Request::Set(setting) => setting.id(),
            Request::Ask(detail) => detail.id(),
            Request::RingStart => RING_START,
            Request::RingStop => RING_STOP,
        }
    }

    pub(super) fn frame(self) -> Result<Vec<u8>, NeverSent> {
        let id = self.id();
        let payload = match self {
            Request::Set(setting) => setting.payload(),
            Request::Ask(_) | Request::RingStart | Request::RingStop => Vec::new(),
        };
        forbidden::sendable(id, &payload)?;
        Ok(frame::encoded(id, &payload))
    }
}

#[cfg(test)]
mod tests;
