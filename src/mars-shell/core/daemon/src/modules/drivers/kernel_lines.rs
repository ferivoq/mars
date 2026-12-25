use std::collections::HashSet;
use std::process::{Command, Stdio};

use mars_redaction::Redaction;

const MOST_LINES: usize = 40;
const MOST_CHARS: usize = 300;
const NVIDIA: &str = "nvidia";
const NVIDIA_KERNEL_PREFIX: &str = "nvrm";
const BLUETOOTH_MODULES: [&str; 2] = ["btusb", "btintel_pcie"];
const BLUETOOTH_PREFIX: &str = "bluetooth";
const SERIAL: &str = "serial";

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
    redaction: &Redaction,
) -> Vec<String> {
    let modules: HashSet<String> = modules.iter().map(|module| plain(module)).collect();
    let mut seen = HashSet::new();
    let mut lines: Vec<String> = kernel_lines
        .lines()
        .filter(|line| comes_from(line, &modules) && !line.to_lowercase().contains(SERIAL))
        .map(|line| {
            redaction
                .redact(line)
                .chars()
                .take(MOST_CHARS)
                .collect::<String>()
        })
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
