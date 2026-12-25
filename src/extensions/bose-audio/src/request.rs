use super::allowed;
use super::allowed::NOTIFICATIONS_ON;
use super::allowed::NeverSent;
use super::frame;
use super::frame::Address;
use super::frame::Frame;
use super::frame::Operator;
use super::readings::Band;

const SILENTLY: u8 = 0;
const PERSISTED: u8 = 1;
const PROMPTS_ON_BIT: u8 = 0x20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Question {
    Version,
    Product,
    Notifications,
    Battery,
    Firmware,
    Mode,
    Modes,
    Cnc,
    Anr,
    Eq,
    Multipoint,
    SelfVoice,
    AutoOff,
    Shortcut,
    Prompts,
}

impl Question {
    #[must_use]
    pub(super) fn address(self) -> Address {
        match self {
            Question::Version => Address::VERSION,
            Question::Product => Address::PRODUCT,
            Question::Notifications => Address::NOTIFICATIONS,
            Question::Battery => Address::BATTERY,
            Question::Firmware => Address::FIRMWARE,
            Question::Mode => Address::CURRENT_MODE,
            Question::Modes => Address::ALL_MODES,
            Question::Cnc => Address::CNC,
            Question::Anr => Address::ANR,
            Question::Eq => Address::EQ,
            Question::Multipoint => Address::MULTIPOINT,
            Question::SelfVoice => Address::SELF_VOICE,
            Question::AutoOff => Address::AUTO_OFF,
            Question::Shortcut => Address::SHORTCUT,
            Question::Prompts => Address::PROMPTS,
        }
    }

    fn operator(self) -> Operator {
        match self {
            Question::Notifications => Operator::SetGet,
            Question::Modes => Operator::Start,
            _ => Operator::Get,
        }
    }

    #[must_use]
    pub(super) fn answered_by(self, frame: &Frame) -> bool {
        let ends_it = match self {
            Question::Modes => Operator::Result,
            _ => Operator::Status,
        };
        let answers = frame.operator == ends_it || frame.operator == Operator::Error;
        answers && frame.address == self.address()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Ask(Question),
    SwitchMode(u8),
    Cnc { step: u8, on: bool },
    Anr(u8),
    Eq { band: Band, value: i8 },
    Multipoint(bool),
    SelfVoice(u8),
    AutoOff(u8),
    Shortcut { button: u8, event: u8, action: u8 },
    Prompts { on: bool, language: u8 },
}

impl Request {
    #[must_use]
    pub(super) fn address(self) -> Address {
        match self {
            Request::Ask(question) => question.address(),
            Request::SwitchMode(_) => Address::CURRENT_MODE,
            Request::Cnc { .. } => Address::CNC,
            Request::Anr(_) => Address::ANR,
            Request::Eq { .. } => Address::EQ,
            Request::Multipoint(_) => Address::MULTIPOINT,
            Request::SelfVoice(_) => Address::SELF_VOICE,
            Request::AutoOff(_) => Address::AUTO_OFF,
            Request::Shortcut { .. } => Address::SHORTCUT,
            Request::Prompts { .. } => Address::PROMPTS,
        }
    }

    fn operator(self) -> Operator {
        match self {
            Request::Ask(question) => question.operator(),
            Request::SwitchMode(_) => Operator::Start,
            _ => Operator::SetGet,
        }
    }

    fn payload(self) -> Vec<u8> {
        match self {
            Request::Ask(Question::Notifications) => NOTIFICATIONS_ON.to_vec(),
            Request::Ask(_) => Vec::new(),
            Request::SwitchMode(index) => vec![index, SILENTLY],
            Request::Cnc { step, on } => vec![step, u8::from(on)],
            Request::Anr(value) => vec![value],
            Request::Eq { band, value } => vec![value.to_le_bytes()[0], band.wire()],
            Request::Multipoint(on) => vec![u8::from(on)],
            Request::SelfVoice(level) => vec![PERSISTED, level],
            Request::AutoOff(minutes) => vec![minutes],
            Request::Shortcut {
                button,
                event,
                action,
            } => vec![button, event, action],
            Request::Prompts { on, language } => {
                vec![if on {
                    PROMPTS_ON_BIT | language
                } else {
                    language
                }]
            }
        }
    }

    pub(super) fn frame(self) -> Result<Vec<u8>, NeverSent> {
        let (address, operator, payload) = (self.address(), self.operator(), self.payload());
        allowed::sendable(address, operator, &payload)?;
        let too_long = NeverSent {
            block: address.block,
            function: address.function,
            operator,
            payload_bytes: payload.len(),
        };
        frame::encoded(address, operator, &payload).ok_or(too_long)
    }
}

#[cfg(test)]
mod tests;
