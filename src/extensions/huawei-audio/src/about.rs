use serde_json::Value;
use serde_json::json;

use super::frame::Frame;

const SOFTWARE_VERSION: u8 = 0x07;
const SERIAL_NUMBER: u8 = 0x09;
const MODEL_NUMBER: u8 = 0x0f;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct About {
    pub model: Option<String>,
    pub software: Option<String>,
    pub serial: Option<String>,
}

impl About {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame) -> About {
        About {
            model: text_in(frame, MODEL_NUMBER),
            software: text_in(frame, SOFTWARE_VERSION),
            serial: text_in(frame, SERIAL_NUMBER),
        }
    }

    #[must_use]
    pub(super) fn lines(&self) -> Vec<Value> {
        let details = [
            ("model", "Model number", &self.model),
            ("software", "Software version", &self.software),
            ("serial", "Serial number", &self.serial),
        ];
        let known = details.into_iter().filter_map(|(key, name, value)| {
            let value = value.as_deref()?;
            Some(json!({"key": key, "name": name, "value": value}))
        });
        known.collect()
    }
}

fn text_in(frame: &Frame, tag: u8) -> Option<String> {
    let bytes = frame.value(tag)?;
    let until_zero = bytes.split(|&byte| byte == 0).next()?;
    let text = str::from_utf8(until_zero).ok()?.trim();
    let printable = text
        .chars()
        .all(|letter| letter.is_ascii_graphic() || letter == ' ');
    (printable && !text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests;
