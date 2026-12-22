use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Value;

#[must_use]
pub(super) fn sole(value: &[u8]) -> Option<u8> {
    match value {
        [byte] => Some(*byte),
        _ => None,
    }
}

#[must_use]
pub(super) fn view(table: &[Choice<u8>], wire: u8) -> Value {
    choices::table_view(table, |_| true, Some(wire), Held::Unreported)
}

#[must_use]
pub(super) fn legal(table: &[Choice<u8>], written: &[u8]) -> bool {
    sole(written).is_some_and(|wire| choices::by_wire(table, wire).is_some())
}

#[must_use]
pub(super) fn flag(value: &[u8]) -> Option<bool> {
    match value {
        [0] => Some(false),
        [1] => Some(true),
        _ => None,
    }
}

#[must_use]
pub(super) fn level(value: &[u8], highest: u8) -> Option<u8> {
    sole(value).filter(|level| *level <= highest)
}

#[cfg(test)]
mod tests;
