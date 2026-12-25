use std::net::Ipv6Addr;

const MAC_TEXT_BYTES: usize = 17;
const BARE_MAC_BYTES: usize = 12;
const BYTE_AND_SEPARATOR: usize = 3;
const MAC_SEPARATORS: [u8; 3] = *b":-_";
const INTERFACE_KINDS: [&[u8]; 3] = [b"wlx", b"enx", b"wwx"];
const IPV6_GROUP_DIGITS: usize = 4;
const IPV4_GROUPS: usize = 4;
const IPV4_GROUP_DIGITS: usize = 3;
const IPV4_GROUP_MAX: u16 = 255;
const DECIMAL: u16 = 10;
const NOWHERE: [Ipv6Addr; 2] = [Ipv6Addr::UNSPECIFIED, Ipv6Addr::LOCALHOST];

pub(crate) fn mac_at(bytes: &[u8], start: usize) -> Option<usize> {
    let candidate = bytes.get(start..start + MAC_TEXT_BYTES)?;
    let separator = candidate[BYTE_AND_SEPARATOR - 1];
    if !MAC_SEPARATORS.contains(&separator) {
        return None;
    }
    let shaped = candidate.iter().enumerate().all(|(index, byte)| {
        if index % BYTE_AND_SEPARATOR == BYTE_AND_SEPARATOR - 1 {
            *byte == separator
        } else {
            byte.is_ascii_hexdigit()
        }
    });
    let goes_on = |neighbours: [Option<&u8>; 4]| {
        let [neighbour, first_digit, second_digit, beyond] = neighbours;
        match neighbour {
            Some(byte) if *byte == separator => {
                [first_digit, second_digit]
                    .iter()
                    .all(|digit| digit.is_some_and(u8::is_ascii_hexdigit))
                    && !beyond.is_some_and(u8::is_ascii_alphanumeric)
            }
            Some(byte) => byte.is_ascii_alphanumeric(),
            None => false,
        }
    };
    let starts_earlier = goes_on([1, 2, 3, 4].map(|back| byte_before(bytes, start, back)));
    let end = start + MAC_TEXT_BYTES;
    let ends_later = goes_on([0, 1, 2, 3].map(|ahead| bytes.get(end + ahead)));
    let in_a_date = separator == b'-' && follows_a_number(&bytes[..start]);
    (shaped && !starts_earlier && !ends_later && !in_a_date).then_some(MAC_TEXT_BYTES)
}

fn follows_a_number(before: &[u8]) -> bool {
    let Some(before) = before.strip_suffix(b"-") else {
        return false;
    };
    let word = before
        .iter()
        .rposition(|byte| !byte.is_ascii_alphanumeric())
        .map_or(before, |end| &before[end + 1..]);
    !word.is_empty() && word.iter().all(u8::is_ascii_digit)
}

fn byte_before(bytes: &[u8], start: usize, back: usize) -> Option<&u8> {
    start.checked_sub(back).and_then(|at| bytes.get(at))
}

pub(crate) fn mac_in_interface_at(bytes: &[u8], start: usize) -> Option<usize> {
    let named = INTERFACE_KINDS
        .iter()
        .any(|kind| bytes[..start].ends_with(kind));
    let digits = hex_digits_at(bytes, start);
    (named && digits == BARE_MAC_BYTES).then_some(BARE_MAC_BYTES)
}

fn hex_digits_at(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .iter()
        .take_while(|byte| byte.is_ascii_hexdigit())
        .count()
}

pub(crate) fn ipv6_at(bytes: &[u8], start: usize) -> Option<usize> {
    let in_address = |byte: &u8| byte.is_ascii_hexdigit() || *byte == b':';
    if continues_address(&bytes[..start]) {
        return None;
    }
    let length = bytes[start..]
        .iter()
        .take_while(|byte| in_address(byte))
        .count();
    let written = &bytes[start..start + length];
    let written = match written {
        [address @ .., b':'] if !address.ends_with(b":") => address,
        written => &bytes[start..start + written.len() + ipv4_tail(bytes, start, written)],
    };
    if bytes
        .get(start + written.len())
        .is_some_and(u8::is_ascii_alphanumeric)
    {
        return None;
    }
    let address: Ipv6Addr = std::str::from_utf8(written).ok()?.parse().ok()?;
    let is_a_path_in_code = !written.iter().any(u8::is_ascii_digit);
    (!NOWHERE.contains(&address) && !is_a_path_in_code).then_some(written.len())
}

fn continues_address(before: &[u8]) -> bool {
    match before {
        [rest @ .., b':'] => {
            let group = rest
                .iter()
                .rev()
                .take_while(|byte| byte.is_ascii_hexdigit())
                .count();
            let beyond = byte_before(rest, rest.len() - group, 1);
            rest.ends_with(b":")
                || ((1..=IPV6_GROUP_DIGITS).contains(&group)
                    && !beyond.is_some_and(u8::is_ascii_alphanumeric))
        }
        [.., byte] => byte.is_ascii_alphanumeric(),
        [] => false,
    }
}

fn ipv4_tail(bytes: &[u8], start: usize, written: &[u8]) -> usize {
    let last_group = written
        .iter()
        .rposition(|byte| *byte == b':')
        .map_or(0, |colon| colon + 1);
    ipv4_at(bytes, start + last_group).map_or(0, |length| last_group + length - written.len())
}

pub(crate) fn ipv4_at(bytes: &[u8], start: usize) -> Option<usize> {
    if start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        return None;
    }
    let mut at = start;
    for group in 0..IPV4_GROUPS {
        if group > 0 {
            if bytes.get(at) != Some(&b'.') {
                return None;
            }
            at += 1;
        }
        let digits = bytes[at..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 || digits > IPV4_GROUP_DIGITS {
            return None;
        }
        let value = bytes[at..at + digits]
            .iter()
            .fold(0, |value, digit| value * DECIMAL + u16::from(digit - b'0'));
        if value > IPV4_GROUP_MAX {
            return None;
        }
        at += digits;
    }
    let continues = match bytes.get(at) {
        Some(b'.') => bytes.get(at + 1).is_some_and(u8::is_ascii_digit),
        Some(byte) => byte.is_ascii_digit(),
        None => false,
    };
    (!continues).then_some(at - start)
}
