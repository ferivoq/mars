use std::fs;
use std::path::Path;
use std::process;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum User {
    Steam,
    Game,
    Other,
}

impl User {
    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            User::Steam => "Steam",
            User::Game => "A game",
            User::Other => "Another app",
        }
    }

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
    let own = process::id().to_string();
    let processes = fs::read_dir(processes)
        .inspect_err(|error| log::warn!("listing the running programs: {error}"))
        .ok()?;
    let using = processes.flatten().filter(|process| {
        let pid = process.file_name();
        let pid = pid.to_str().unwrap_or_default();
        pid.starts_with(|first: char| first.is_ascii_digit())
            && pid != own
            && holds(&process.path(), node)
    });
    let users = using.map(|process| {
        let name = fs::read_to_string(process.path().join("comm"));
        User::of_process(name.unwrap_or_default().trim_end())
    });
    users.min_by_key(|user| match user {
        User::Game => 0,
        User::Steam => 1,
        User::Other => 2,
    })
}

fn holds(process: &Path, node: &Path) -> bool {
    let Ok(open) = fs::read_dir(process.join("fd")) else {
        return false;
    };
    open.flatten()
        .any(|file| fs::read_link(file.path()).is_ok_and(|held| held == node))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    const NODE: &str = "/dev/hidraw4";

    fn running(processes: &Path, pid: &str, name: &str, holds: &str) {
        let open = processes.join(pid).join("fd");
        fs::create_dir_all(&open).unwrap();
        fs::write(processes.join(pid).join("comm"), format!("{name}\n")).unwrap();
        symlink(holds, open.join("5")).unwrap();
    }

    #[test]
    fn a_program_holding_the_node_uses_it_and_a_game_is_named_before_steam() {
        let folder = tempfile::tempdir().unwrap();
        let processes = folder.path();
        let user = || user_of(processes, Path::new(NODE));
        running(processes, "10", "bash", "/dev/null");
        running(processes, &process::id().to_string(), "steam", NODE);
        assert_eq!(user(), None);
        running(processes, "11", "firefox", NODE);
        assert_eq!(user(), Some(User::Other));
        running(processes, "12", "steam", NODE);
        assert_eq!(user(), Some(User::Steam));
        running(processes, "13", "winedevice.exe", NODE);
        assert_eq!(user(), Some(User::Game));
    }
}
