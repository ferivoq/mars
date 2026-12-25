use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::util::extension_unit::names_an_extension_unit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum User {
    Game,
    Steam,
    Other,
}

impl User {
    fn of_process(name: &str) -> User {
        let name = name.to_ascii_lowercase();
        if name == "steam" {
            User::Steam
        } else if Path::new(&name)
            .extension()
            .is_some_and(|kind| kind == "exe")
        {
            User::Game
        } else {
            User::Other
        }
    }
}

#[must_use]
pub(super) fn user_of(processes: &Path, node: &Path) -> Option<User> {
    let processes = fs::read_dir(processes)
        .inspect_err(|error| log::warn!("listing the running programs: {error}"))
        .ok()?;
    processes
        .flatten()
        .filter(|process| {
            let pid = process.file_name();
            pid.as_encoded_bytes().iter().all(u8::is_ascii_digit)
        })
        .map(|process| process.path())
        .filter(|process| holds(process, node) && !is_an_extension(process))
        .map(|process| {
            let name = fs::read_to_string(process.join("comm"));
            User::of_process(name.unwrap_or_default().trim_end())
        })
        .min()
}

fn holds(process: &Path, node: &Path) -> bool {
    let Ok(open) = fs::read_dir(process.join("fd")) else {
        return false;
    };
    open.flatten()
        .any(|file| fs::read_link(file.path()).is_ok_and(|held| held == node))
}

fn is_an_extension(process: &Path) -> bool {
    fs::read_to_string(process.join("cgroup"))
        .is_ok_and(|cgroups| names_an_extension_unit(&cgroups))
}
