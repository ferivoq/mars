use crate::identifiers::ends_with_ignoring_case;

const NAMES_A_LOGIN: [&[u8]; 5] = [
    b"invalid user ",
    b"user=",
    b"logname=",
    b"acct=",
    b"su (to ",
];
const ENDS_A_LOGIN: &[u8] = b",;:\"'`()";
const EVERYONE_HAS: &[u8] = b"root";
const HIDDEN: u8 = b'<';
const RAN: &[u8] = b"COMMAND=";

pub(crate) fn login_at(bytes: &[u8], start: usize) -> Option<usize> {
    let before = &bytes[..start];
    let before = before.strip_suffix(b"\"").unwrap_or(before);
    let named = NAMES_A_LOGIN
        .iter()
        .any(|mark| ends_with_ignoring_case(before, mark));
    if !named {
        return None;
    }
    let length = bytes[start..]
        .iter()
        .take_while(|byte| !byte.is_ascii_whitespace() && !ENDS_A_LOGIN.contains(byte))
        .count();
    let login = &bytes[start..start + length];
    let tells_nothing = login.first().is_none_or(|first| *first == HIDDEN)
        || login == EVERYONE_HAS
        || login.iter().all(u8::is_ascii_digit);
    (!tells_nothing).then_some(length)
}

pub(crate) fn arguments_at(bytes: &[u8], start: usize) -> Option<usize> {
    let before = bytes[..start].strip_suffix(b" ")?;
    let program = before
        .iter()
        .rposition(u8::is_ascii_whitespace)
        .map_or(before, |space| &before[space + 1..]);
    if !program.starts_with(RAN) {
        return None;
    }
    let length = bytes[start..]
        .iter()
        .take_while(|byte| **byte != b'\n')
        .count();
    (length > 0).then_some(length)
}
