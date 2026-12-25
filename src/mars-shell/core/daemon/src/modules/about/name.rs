use std::fs;
use std::path::Path;
use std::time::Duration;

use zbus::Connection;

use crate::mailbox::CmdError;
use crate::util::bus_call::{self, Call, CallError, Target};
use crate::util::objmgr;
use crate::util::permission;
use crate::util::shell_words;
use crate::util::sysfs;

const SERVICE: &str = "org.freedesktop.hostname1";
const HOSTNAMED: Target<'static> = Target {
    service: SERVICE,
    path: "/org/freedesktop/hostname1",
    interface: SERVICE,
};
const SET_BOTH_NAMES: &str = "org.freedesktop.hostname1.set-static-hostname";
const SET_PRETTY_NAME: &str = "org.freedesktop.hostname1.set-machine-info";
const MACHINE_INFO: &str = "etc/machine-info";
const PRETTY_KEY: &str = "PRETTY_HOSTNAME=";
const KERNEL_NAME: &str = "proc/sys/kernel/hostname";
const STATIC_NAME: &str = "etc/hostname";
const MAY_ASK_PASSWORD: bool = true;
const PASSWORD_ANSWERED_WITHIN: Duration = Duration::from_mins(2);
const LONGEST_CHARS: usize = 40;
const LONGEST_NETWORK_NAME: usize = 63;
const APOSTROPHES: [char; 3] = ['\'', '’', '‘'];
const DASH: char = '-';

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Names {
    pub(super) pretty: Option<String>,
    pub(super) network: Option<String>,
    pub(super) current: Option<String>,
}

impl Names {
    #[must_use]
    pub(super) fn read(root: &Path) -> Names {
        Names {
            pretty: fs::read_to_string(root.join(MACHINE_INFO))
                .ok()
                .and_then(|info| pretty_in(&info)),
            network: sysfs::text(&root.join(STATIC_NAME)),
            current: sysfs::text(&root.join(KERNEL_NAME)),
        }
    }

    #[must_use]
    pub(super) fn shown(self) -> Option<String> {
        self.pretty.or(self.network).or(self.current)
    }
}

fn pretty_in(machine_info: &str) -> Option<String> {
    let value = machine_info
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix(PRETTY_KEY))?;
    Some(shell_words::shell_argv(value)?.join(" ")).filter(|name| !name.trim().is_empty())
}

pub(super) async fn rename(wanted: &str, now: &Names) -> Result<String, CmdError> {
    let name = checked(wanted)?;
    let network = network_name(&name).filter(|name| now.network.as_ref() != Some(name));
    let connection = objmgr::system_bus()
        .await
        .map_err(|error| CmdError::new("failed", error.to_string()))?;
    let action = if network.is_some() {
        SET_BOTH_NAMES
    } else {
        SET_PRETTY_NAME
    };
    let named = async {
        permission::granted(&connection, action, PASSWORD_ANSWERED_WITHIN).await?;
        set(&connection, &name, network.as_deref(), now).await
    };
    named.await.map_err(|error| CmdError::from(&error))?;
    Ok(name)
}

async fn set(
    connection: &Connection,
    name: &str,
    network: Option<&str>,
    now: &Names,
) -> Result<(), CallError> {
    if let Some(network) = network {
        told(connection, "SetStaticHostname", network).await?;
    }
    let shown = told(connection, "SetPrettyHostname", name).await;
    if shown.is_err() && network.is_some() {
        let before = now.network.as_deref().unwrap_or_default();
        if let Err(error) = told(connection, "SetStaticHostname", before).await {
            log::warn!("about: the network name stays changed: {error}");
        }
    }
    shown
}

async fn told(connection: &Connection, method: &str, name: &str) -> Result<(), CallError> {
    let call = Call::may_ask_password(method, PASSWORD_ANSWERED_WITHIN);
    bus_call::answered(connection, &HOSTNAMED, &call, &(name, MAY_ASK_PASSWORD)).await
}

fn checked(wanted: &str) -> Result<String, CmdError> {
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let name = words.join(" ");
    if name.is_empty() {
        return Err(CmdError::bad_request("name: empty".to_string()));
    }
    if name.chars().count() > LONGEST_CHARS {
        return Err(CmdError::bad_request(format!(
            "name: longer than {LONGEST_CHARS} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(CmdError::bad_request(
            "name: has a control character".to_string(),
        ));
    }
    Ok(name)
}

fn network_name(name: &str) -> Option<String> {
    let mut network = String::with_capacity(name.len());
    for character in name.chars().filter(|name| !APOSTROPHES.contains(name)) {
        for lower in character.to_lowercase() {
            match lower {
                'a'..='z' | '0'..='9' => network.push(lower),
                '\u{300}'..='\u{36f}' => {}
                _ => match plain_letters(lower) {
                    Some(letters) => network.push_str(letters),
                    None if !network.is_empty() && !network.ends_with(DASH) => network.push(DASH),
                    None => {}
                },
            }
        }
    }
    network.truncate(LONGEST_NETWORK_NAME);
    let network = network.trim_end_matches(DASH);
    (!network.is_empty()).then(|| network.to_string())
}

fn plain_letters(letter: char) -> Option<&'static str> {
    Some(match letter {
        'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ț' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
