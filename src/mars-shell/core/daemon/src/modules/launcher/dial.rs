use serde_json::json;

use super::act::Act;
use super::calc;
use super::row::Row;
use super::settings::Phone;
use super::things::{self, CALL_VERB};
use crate::util::phone_number::{self, GLYPH_CALL, PhoneNumber};

pub(super) const KIND: &str = "Phone";
const ASKED_SCORE: f64 = calc::SCORE + 1.0;
const BARE_SCORE: f64 = calc::SCORE - 1.0;

fn split_asking(text: &str) -> (bool, &str) {
    let text = text.trim();
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    if things::verb(&first.to_lowercase()) == Some(CALL_VERB) {
        (true, rest)
    } else {
        (false, text)
    }
}

#[must_use]
pub(super) fn row(text: &str, phone: Option<&Phone>) -> Option<Row> {
    let phone = phone?;
    let (asked, rest) = split_asking(text);
    let PhoneNumber { number, shown } = if asked {
        phone_number::parse(rest)
    } else {
        phone_number::parse_bare(rest)
    }?;
    let score = if asked { ASKED_SCORE } else { BARE_SCORE };
    let mut row = Row::new(
        format!("Call {shown}"),
        KIND,
        score,
        format!("dial:{number}"),
    );
    if !phone.device_name.is_empty() {
        row.sub = format!("on {}", phone.device_name);
    }
    row.glyph = GLYPH_CALL.into();
    row.act = Some(Act::command("inbox.call_number", json!({"number": number})));
    Some(row)
}

#[cfg(test)]
mod tests;
