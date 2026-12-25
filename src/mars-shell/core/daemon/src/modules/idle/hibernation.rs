use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::mailbox::CmdError;
use crate::util::root_socket::{self, Wording};
use crate::util::system_root;

pub(super) const HIBERNATE_AFTER: &str = "hibernate_after";
const NEVER: u64 = 0;
const AFTER_CHOICES: [u64; 5] = [7_200, 21_600, 43_200, 86_400, NEVER];
const DEFAULT_AFTER: u64 = 43_200;
const CHOSEN_FILE: &str = "etc/systemd/sleep.conf.d/zz-mars-hibernate.conf";
const DELAY_KEY: &str = "HibernateDelaySec=";
const NEVER_LINE: &str = "AllowSuspendThenHibernate=no";
const REQUEST: &str = "hibernate-after";
const NEVER_WORD: &str = "never";
const ROOT_ANSWER_WITHIN: Duration = Duration::from_secs(5);
const SLEEP_STATES: &str = "sys/power/state";
const TO_DISK: &str = "disk";
const DISK_MODES: &str = "sys/power/disk";
const DISK_DISABLED: &str = "[disabled]";
const SWAPS: &str = "proc/swaps";
const SWAP_IN_MEMORY: &str = "/dev/zram";
const WORDING: Wording = Wording {
    not_set_up: "Run setup.sh to set up power control",
    denied: "Only an administrator can change when the computer hibernates",
    unanswered: "Hibernation wasn't changed: the root side gave no answer",
};

pub(super) struct Hibernation {
    after: u64,
}

impl Hibernation {
    pub(super) fn of_machine(root: &Path, has_battery: bool) -> Option<Hibernation> {
        (has_battery && machine_can(root)).then(|| Hibernation {
            after: after_chosen(&read(root, CHOSEN_FILE)),
        })
    }

    #[must_use]
    pub(super) fn after(&self) -> u64 {
        self.after
    }

    pub(super) async fn change(&mut self, asked: &Value) -> Result<(), CmdError> {
        let after = asked
            .as_u64()
            .filter(|after| AFTER_CHOICES.contains(after))
            .ok_or_else(|| {
                CmdError::bad_request(format!("{HIBERNATE_AFTER}: one of {AFTER_CHOICES:?}"))
            })?;
        let socket = system_root().join(mars_power_state::ROOT_SOCKET);
        tokio::task::spawn_blocking(move || written(&socket, after))
            .await
            .map_err(|error| CmdError::new("internal", error.to_string()))??;
        self.after = after;
        Ok(())
    }
}

fn written(socket: &Path, after: u64) -> Result<(), CmdError> {
    let word = if after == NEVER {
        NEVER_WORD.to_string()
    } else {
        after.to_string()
    };
    root_socket::asked(socket, &format!("{REQUEST} {word}"), ROOT_ANSWER_WITHIN)
        .map_err(|failure| failure.to_cmd_error(&WORDING))
}

fn after_chosen(text: &str) -> u64 {
    if text.lines().any(|line| line == NEVER_LINE) {
        return NEVER;
    }
    text.lines()
        .find_map(|line| line.strip_prefix(DELAY_KEY)?.parse().ok())
        .unwrap_or(DEFAULT_AFTER)
}

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap_or_default()
}

fn machine_can(root: &Path) -> bool {
    let kernel_can = read(root, SLEEP_STATES)
        .split_whitespace()
        .any(|state| state == TO_DISK)
        && !read(root, DISK_MODES).contains(DISK_DISABLED);
    let swap_on_disk = read(root, SWAPS)
        .lines()
        .skip(1)
        .any(|swap| !swap.starts_with(SWAP_IN_MEMORY));
    kernel_can && swap_on_disk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_the_root_side_writes_reads_back() {
        assert_eq!(after_chosen(""), DEFAULT_AFTER);
        assert_eq!(
            after_chosen("# mars\n[Sleep]\nHibernateDelaySec=7200\n"),
            7_200
        );
        assert_eq!(
            after_chosen("[Sleep]\nAllowSuspendThenHibernate=no\n"),
            NEVER
        );
        assert_eq!(after_chosen("[Sleep]\n"), DEFAULT_AFTER);
    }

    #[test]
    fn hibernating_takes_a_kernel_that_can_and_swap_on_a_disk() {
        const ON_DISK: &str = "/swapfile file 25165820 0 0\n";
        const IN_MEMORY: &str = "/dev/zram0 partition 8388604 0 100\n";
        let root = std::env::temp_dir().join(format!("mars-hibernation-{}", std::process::id()));
        fs::create_dir_all(root.join("sys/power")).unwrap();
        fs::create_dir_all(root.join("proc")).unwrap();
        let can = |states: &str, modes: &str, swap: &str| {
            fs::write(root.join(SLEEP_STATES), states).unwrap();
            fs::write(root.join(DISK_MODES), modes).unwrap();
            fs::write(root.join(SWAPS), format!("Filename Type Size\n{swap}")).unwrap();
            machine_can(&root)
        };
        let answers = [
            can("freeze mem disk\n", "[platform] shutdown\n", ON_DISK),
            can("freeze mem disk\n", "[platform] shutdown\n", IN_MEMORY),
            can("freeze mem disk\n", "[platform] shutdown\n", ""),
            can("freeze mem disk\n", "[disabled]\n", ON_DISK),
            can("freeze mem\n", "[platform] shutdown\n", ON_DISK),
        ];
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(answers, [true, false, false, false, false]);
    }
}
