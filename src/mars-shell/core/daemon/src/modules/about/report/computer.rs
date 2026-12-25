use std::path::Path;

use serde_json::Value;

use super::super::hardware::Hardware;
use super::super::{hardware_fixes, software};

const BYTES_PER_GB: u64 = 1 << 30;

pub(super) fn lines(root: &Path, mars: &Value, hyprland: Option<&str>) -> Vec<String> {
    let os = software::os_json();
    let fixes: Vec<String> = hardware_fixes::installed(root, &mars_prefix::share())
        .into_iter()
        .map(|fix| fix.id)
        .collect();
    let mut lines = vec![programs_line(
        &os,
        mars,
        software::kernel_release().as_deref(),
        hyprland,
    )];
    lines.extend(hardware_lines(&Hardware::read(root)));
    lines.push(if fixes.is_empty() {
        "Hardware fixes: none".to_string()
    } else {
        format!("Hardware fixes: {}", fixes.join(", "))
    });
    lines
}

fn programs_line(os: &Value, mars: &Value, kernel: Option<&str>, hyprland: Option<&str>) -> String {
    let build = mars["version"].as_str().unwrap_or_default();
    let changed = if mars["changes"].as_bool().unwrap_or_default() {
        ", with local changes"
    } else {
        ""
    };
    let system = format!(
        "{} {} ({build}{changed})",
        os["name"].as_str().unwrap_or("Mars"),
        os["version"].as_str().unwrap_or_default()
    );
    [
        Some(system),
        kernel.map(|version| format!("Linux {version}")),
        hyprland.map(|version| format!("Hyprland {version}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<String>>()
    .join(", ")
}

fn hardware_lines(hardware: &Hardware) -> Vec<String> {
    let firmware = hardware.firmware.as_ref().map(|firmware| {
        let month = firmware.month.as_ref().map(|month| format!(" ({month})"));
        format!("firmware {}{}", firmware.version, month.unwrap_or_default())
    });
    let machine = hardware
        .machine
        .as_ref()
        .map(|machine| machine.name.clone());
    let named: Vec<String> = machine.into_iter().chain(firmware).collect();
    let memory = format!(
        "{} GB",
        (hardware.memory_bytes + BYTES_PER_GB / 2) / BYTES_PER_GB
    );
    let parts: Vec<String> = [hardware.processor.name.clone()]
        .into_iter()
        .chain(hardware.graphics.iter().map(|chip| chip.name.clone()))
        .chain([memory])
        .filter(|part| !part.is_empty())
        .collect();
    [named, parts]
        .into_iter()
        .filter(|parts| !parts.is_empty())
        .map(|parts| parts.join(", "))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_programs_and_their_versions_share_a_line() {
        let os = json!({"name": "Mars", "version": "1.0 Beta"});
        let mars = json!({"version": "abc1234", "changes": true});
        assert_eq!(
            programs_line(&os, &mars, Some("7.3.8-zen1"), Some("0.57.2")),
            "Mars 1.0 Beta (abc1234, with local changes), Linux 7.3.8-zen1, Hyprland 0.57.2"
        );
        let mars = json!({"version": "2026.12.24", "changes": false});
        assert_eq!(
            programs_line(&os, &mars, None, None),
            "Mars 1.0 Beta (2026.12.24)"
        );
    }
}
