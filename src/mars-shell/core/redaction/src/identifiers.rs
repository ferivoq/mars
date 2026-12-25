const UUID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
const MACHINE_ID_DIGITS: usize = 32;
const DASHES: [&[u8]; 2] = [b"-", ESCAPED_DASH];
const ESCAPED_DASH: &[u8] = b"\\x2d";
const DISK_IDS: [&[u8]; 2] = [b"/by-id/", b"by\\x2did-"];
const DISK_LABELS: [&[u8]; 2] = [b"/by-label/", b"by\\x2dlabel-"];
const SERIAL: &[u8] = b"serial";
const SERIAL_NAMES: [&[u8]; 6] = [b"number", b"no", b"no.", b"num", b"id", b"short"];
const SHORTEST_SERIAL: usize = 4;
const SHORTEST_DOMAIN_ENDING: usize = 2;
const UNIT_KINDS: [&[u8]; 11] = [
    b"service",
    b"socket",
    b"target",
    b"timer",
    b"scope",
    b"slice",
    b"mount",
    b"automount",
    b"swap",
    b"path",
    b"device",
];

pub(crate) fn uuid_at(bytes: &[u8], start: usize) -> Option<usize> {
    let before = &bytes[..start];
    if before.last().is_some_and(u8::is_ascii_alphanumeric) && !before.ends_with(ESCAPED_DASH) {
        return None;
    }
    let length = match hex_digits(&bytes[start..]) {
        MACHINE_ID_DIGITS => MACHINE_ID_DIGITS,
        _ => dashed_uuid(&bytes[start..])?,
    };
    let after = bytes.get(start + length);
    (!after.is_some_and(u8::is_ascii_alphanumeric)).then_some(length)
}

fn dashed_uuid(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    for (index, digits) in UUID_GROUPS.into_iter().enumerate() {
        if index > 0 {
            at += DASHES
                .iter()
                .find(|dash| bytes[at..].starts_with(dash))?
                .len();
        }
        if hex_digits(&bytes[at..]) != digits {
            return None;
        }
        at += digits;
    }
    Some(at)
}

fn hex_digits(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_hexdigit())
        .count()
}

pub(crate) fn disk_id_at(bytes: &[u8], start: usize) -> Option<usize> {
    named_after(&DISK_IDS, bytes, start)
}

pub(crate) fn disk_label_at(bytes: &[u8], start: usize) -> Option<usize> {
    named_after(&DISK_LABELS, bytes, start)
}

fn named_after(marks: &[&[u8]], bytes: &[u8], start: usize) -> Option<usize> {
    if !marks.iter().any(|mark| bytes[..start].ends_with(mark)) {
        return None;
    }
    let length = bytes[start..]
        .iter()
        .take_while(|byte| !byte.is_ascii_whitespace() && !b"\"',;:)".contains(byte))
        .count();
    (length > 0).then_some(length)
}

pub(crate) fn serial_at(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes.get(start)?.is_ascii_alphanumeric() {
        return None;
    }
    let (named, said) = without_separators(&bytes[..start])?;
    let is_serial = ends_with_ignoring_case(named, SERIAL)
        || SERIAL_NAMES.iter().any(|name| {
            ends_with_ignoring_case(named, name)
                && ends_with_ignoring_case(
                    trimmed_end(&named[..named.len() - name.len()], b" _-."),
                    SERIAL,
                )
        });
    if !is_serial {
        return None;
    }
    let written = bytes[start..]
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(byte))
        .count();
    let written = trimmed_end(&bytes[start..start + written], b"-_./");
    let has_digit = written.iter().any(u8::is_ascii_digit);
    let is_value = match said {
        Separator::Sign => written.len() >= SHORTEST_SERIAL || has_digit,
        Separator::Space => has_digit,
    };
    is_value.then_some(written.len())
}

enum Separator {
    Sign,
    Space,
}

fn without_separators(before: &[u8]) -> Option<(&[u8], Separator)> {
    let named = trimmed_end(before, b" \t\"':=#");
    let separators = &before[named.len()..];
    if separators.is_empty() {
        return None;
    }
    let sign = separators.iter().any(|byte| b":=#".contains(byte));
    Some((
        named,
        if sign {
            Separator::Sign
        } else {
            Separator::Space
        },
    ))
}

fn trimmed_end<'bytes>(bytes: &'bytes [u8], dropped: &[u8]) -> &'bytes [u8] {
    let kept = bytes
        .iter()
        .rposition(|byte| !dropped.contains(byte))
        .map_or(0, |last| last + 1);
    &bytes[..kept]
}

pub(crate) fn ends_with_ignoring_case(bytes: &[u8], ending: &[u8]) -> bool {
    bytes
        .len()
        .checked_sub(ending.len())
        .is_some_and(|at| bytes[at..].eq_ignore_ascii_case(ending))
}

pub(crate) fn email_at(bytes: &[u8], start: usize) -> Option<usize> {
    if start > 0 && in_mailbox(bytes[start - 1]) {
        return None;
    }
    let mailbox = bytes[start..]
        .iter()
        .take_while(|byte| in_mailbox(**byte))
        .count();
    if mailbox == 0 || bytes.get(start + mailbox) != Some(&b'@') {
        return None;
    }
    let domain = domain_at(&bytes[start + mailbox + 1..])?;
    Some(mailbox + 1 + domain)
}

fn in_mailbox(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || !byte.is_ascii() || b"._%+-".contains(&byte)
}

fn domain_at(bytes: &[u8]) -> Option<usize> {
    let written = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || !byte.is_ascii() || b".-".contains(byte))
        .count();
    let domain = trimmed_end(&bytes[..written], b".-");
    let dot = domain.iter().rposition(|byte| *byte == b'.')?;
    let ending = &domain[dot + 1..];
    let is_domain = ending.len() >= SHORTEST_DOMAIN_ENDING
        && !ending.iter().any(u8::is_ascii_digit)
        && !UNIT_KINDS.contains(&ending);
    is_domain.then_some(domain.len())
}
