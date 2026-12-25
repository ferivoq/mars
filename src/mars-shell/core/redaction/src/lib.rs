mod addresses;
mod fit;
mod identifiers;
mod logins;
mod words;

use std::collections::BTreeSet;

use words::Words;

pub use fit::cut;
pub use fit::most_that_fit;

const HOME: &str = "/home/";
const ENDS_A_NAME: &[u8] = b"/:,;\"'`()";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivateWords {
    pub users: BTreeSet<String>,
    pub full_names: BTreeSet<String>,
    pub hosts: BTreeSet<String>,
    pub wifi: BTreeSet<String>,
    pub devices: BTreeSet<String>,
    pub serials: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Kept {
    pub words: &'static [&'static str],
    pub joined: fn(&str) -> bool,
}

impl Kept {
    #[must_use]
    pub const fn words(words: &'static [&'static str]) -> Self {
        Self {
            words,
            joined: |_| false,
        }
    }
}

pub struct Redaction {
    words: Words,
}

impl Redaction {
    #[must_use]
    pub fn new(private: &PrivateWords, kept: Kept) -> Self {
        Self {
            words: Words::new(private, kept),
        }
    }

    #[must_use]
    pub fn redact(&self, text: &str) -> String {
        let unmailed = replace_matches(text, identifiers::email_at, "<email>");
        let unaddressed = replace_all(unmailed, &SHAPED);
        let named = self.words.replaced_in(&unaddressed);
        replace_all(named, &NAMED_BY_WHAT_IS_BEFORE)
    }
}

type Matcher = fn(&[u8], usize) -> Option<usize>;

const SHAPED: [(Matcher, &str); 7] = [
    (identifiers::disk_id_at, "<serial>"),
    (identifiers::disk_label_at, "<label>"),
    (identifiers::uuid_at, "<id>"),
    (addresses::mac_at, "<mac>"),
    (addresses::mac_in_interface_at, "<mac>"),
    (addresses::ipv6_at, "<ip>"),
    (addresses::ipv4_at, "<ip>"),
];
const NAMED_BY_WHAT_IS_BEFORE: [(Matcher, &str); 4] = [
    (identifiers::serial_at, "<serial>"),
    (home_owner_at, "<user>"),
    (logins::login_at, "<user>"),
    (logins::arguments_at, "<arguments>"),
];

fn replace_all(text: String, matchers: &[(Matcher, &str)]) -> String {
    matchers.iter().fold(text, |text, (matcher, placeholder)| {
        replace_matches(&text, *matcher, placeholder)
    })
}

fn replace_matches(text: &str, length_at: Matcher, placeholder: &str) -> String {
    let bytes = text.as_bytes();
    let mut redacted = String::with_capacity(text.len());
    let mut copied_to = 0;
    let mut at = 0;
    while at < bytes.len() {
        match length_at(bytes, at) {
            Some(length) => {
                redacted.push_str(&text[copied_to..at]);
                redacted.push_str(placeholder);
                at += length;
                copied_to = at;
            }
            None => at += 1,
        }
    }
    redacted.push_str(&text[copied_to..]);
    redacted
}

fn home_owner_at(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes[..start].ends_with(HOME.as_bytes()) {
        return None;
    }
    let name = bytes[start..]
        .iter()
        .take_while(|byte| !byte.is_ascii_whitespace() && !ENDS_A_NAME.contains(byte))
        .count();
    (name > 0).then_some(name)
}

#[cfg(test)]
mod tests;
