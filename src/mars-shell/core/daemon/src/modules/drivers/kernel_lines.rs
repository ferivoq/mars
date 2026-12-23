use std::collections::HashSet;
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use regex::Regex;

const MOST_LINES: usize = 40;
const MOST_CHARS: usize = 300;
const NVIDIA: &str = "nvidia";
const NVIDIA_KERNEL_PREFIX: &str = "nvrm";
const BLUETOOTH_MODULES: [&str; 2] = ["btusb", "btintel_pcie"];
const BLUETOOTH_PREFIX: &str = "bluetooth";
const SERIAL: &str = "serial";
const LEFT_OUT: &str = "[left out]";
const SHORTEST_NAME: usize = 2;

static ADDRESSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b|\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b",
    )
    .expect("the pattern of network addresses and UUIDs is a valid regex")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    This,
    Previous,
}

impl Start {
    fn boot(self) -> &'static str {
        match self {
            Start::This => "--boot=0",
            Start::Previous => "--boot=-1",
        }
    }
}

#[must_use]
pub(super) fn warnings(start: Start) -> Option<String> {
    let warnings = kernel_log(start, &["--priority=warning"])?;
    if warnings.is_empty() && kernel_log(start, &["--lines=1"])?.is_empty() {
        return None;
    }
    Some(warnings)
}

fn kernel_log(start: Start, wanted: &[&str]) -> Option<String> {
    let output = Command::new("journalctl")
        .args(["--dmesg", "--output=cat", "--no-pager", "--quiet"])
        .arg(start.boot())
        .args(wanted)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .inspect_err(|error| log::info!("drivers: reading the kernel's warnings: {error}"))
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[must_use]
pub(super) fn about_modules(
    kernel_lines: &str,
    modules: &HashSet<String>,
    private_names: &[String],
) -> Vec<String> {
    let modules: HashSet<String> = modules.iter().map(|module| plain(module)).collect();
    let mut seen = HashSet::new();
    let mut lines: Vec<String> = kernel_lines
        .lines()
        .filter(|line| comes_from(line, &modules) && !line.to_lowercase().contains(SERIAL))
        .map(|line| without_private(line, private_names))
        .filter(|line| seen.insert(line.clone()))
        .collect();
    lines.split_off(lines.len().saturating_sub(MOST_LINES))
}

fn comes_from(line: &str, modules: &HashSet<String>) -> bool {
    let head = plain(line.split([' ', ':']).next().unwrap_or_default());
    if modules.contains(&head) {
        return true;
    }
    if modules.contains(NVIDIA) && (head.starts_with(NVIDIA) || head == NVIDIA_KERNEL_PREFIX) {
        return true;
    }
    if head == BLUETOOTH_PREFIX {
        return BLUETOOTH_MODULES
            .iter()
            .any(|module| modules.contains(*module));
    }
    line.starts_with('[')
        && modules
            .iter()
            .any(|module| plain(line).contains(&format!("[{module}")))
}

fn plain(name: &str) -> String {
    name.to_lowercase().replace('-', "_")
}

#[must_use]
pub(super) fn without_private(line: &str, private_names: &[String]) -> String {
    let mut line = ADDRESSES.replace_all(line, LEFT_OUT).into_owned();
    for name in private_names
        .iter()
        .filter(|name| name.chars().count() >= SHORTEST_NAME)
    {
        let whole_word = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(name)));
        if let Ok(whole_word) = whole_word {
            line = whole_word.replace_all(&line, LEFT_OUT).into_owned();
        }
    }
    line.chars().take(MOST_CHARS).collect()
}
