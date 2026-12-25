use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::Value as Json;
use serde_json::json;

use super::key_values;
use super::key_values::Value;
use crate::util::steam::app_info::CompatTool;

const OF_EVERY_USER: &str = "usr/share/steam/compatibilitytools.d";
const OF_THIS_USER: &str = "compatibilitytools.d";
const PACKAGED_GE: &str = "proton-ge-custom";
const TOOL_FILE: &str = "compatibilitytool.vdf";
const TOOLS_PATH: [&str; 2] = ["compatibilitytools", "compat_tools"];
const WINDOWS: &str = "windows";
const RUNS_LINUX_GAMES: &str = "steamlinuxruntime";
const GE_NAME: &str = "GE-Proton";
pub(super) const GE_KEY: &str = "ge_proton";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tool {
    steams_name: String,
    shown: String,
    packaged_ge: bool,
}

impl Tool {
    fn key(&self) -> &str {
        if self.packaged_ge {
            GE_KEY
        } else {
            &self.steams_name
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct CompatTools(Vec<Tool>);

fn tools_in(file: &Path) -> Vec<Tool> {
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };
    let Some(tools) = key_values::parse(&text).and_then(|root| root.into_path(&text, &TOOLS_PATH))
    else {
        return Vec::new();
    };
    tools
        .pairs
        .iter()
        .filter_map(|pair| {
            let Value::Block(about) = &pair.value else {
                return None;
            };
            let text_of = |key: &str| Some(&text[about.texts_named(&text, key).next()?]);
            if text_of("from_oslist").is_some_and(|systems| systems != WINDOWS) {
                return None;
            }
            let steams_name = text[pair.key.clone()].to_string();
            Some(Tool {
                shown: text_of("display_name").unwrap_or(&steams_name).to_string(),
                steams_name,
                packaged_ge: false,
            })
        })
        .collect()
}

fn tools_under(folder: &Path) -> Vec<Tool> {
    let Ok(listing) = fs::read_dir(folder) else {
        return Vec::new();
    };
    listing
        .flatten()
        .flat_map(|tool| {
            let mut tools = tools_in(&tool.path().join(TOOL_FILE));
            if tool.file_name() == PACKAGED_GE && folder.ends_with(OF_EVERY_USER) {
                for tool in &mut tools {
                    tool.packaged_ge = true;
                    tool.shown = GE_NAME.to_string();
                }
            }
            tools
        })
        .collect()
}

#[must_use]
pub(super) fn ge_is_installed(sysroot: &Path) -> bool {
    !tools_in(
        &sysroot
            .join(OF_EVERY_USER)
            .join(PACKAGED_GE)
            .join(TOOL_FILE),
    )
    .is_empty()
}

fn short_name(name: &str) -> &str {
    let (version, _) = name.rsplit_once('-').unwrap_or((name, ""));
    let numbered = version
        .rsplit(' ')
        .next()
        .is_some_and(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    if numbered {
        version.strip_suffix(".0").unwrap_or(version)
    } else {
        name
    }
}

fn version_in(name: &str) -> u64 {
    let digits: String = name
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap_or(u64::MAX)
}

impl CompatTools {
    #[must_use]
    pub(super) fn installed(
        root: &Path,
        sysroot: &Path,
        offered_by_steam: &BTreeMap<String, CompatTool>,
        installed_apps: &HashSet<&str>,
    ) -> CompatTools {
        let mut custom = tools_under(&sysroot.join(OF_EVERY_USER));
        custom.extend(tools_under(&root.join(OF_THIS_USER)));
        custom.sort_by_key(|tool| (!tool.packaged_ge, Reverse(version_in(&tool.shown))));
        let after_ge = usize::from(custom.first().is_some_and(|tool| tool.packaged_ge));
        let mut steams_own: Vec<Tool> = offered_by_steam
            .iter()
            .filter(|(_, tool)| {
                tool.runs == WINDOWS && installed_apps.contains(tool.app_id.to_string().as_str())
            })
            .map(|(steams_name, tool)| Tool {
                steams_name: steams_name.clone(),
                shown: short_name(&tool.name).to_string(),
                packaged_ge: false,
            })
            .collect();
        steams_own.sort_by_key(|tool| Reverse(version_in(&tool.shown)));
        custom.splice(after_ge..after_ge, steams_own);
        CompatTools(custom)
    }

    #[must_use]
    pub(super) fn steams_name(&self, key: &str) -> Option<&str> {
        let tool = self.0.iter().find(|tool| tool.key() == key)?;
        Some(&tool.steams_name)
    }

    #[must_use]
    pub(super) fn key_of(&self, steams_name: &str) -> Option<String> {
        if steams_name.to_lowercase().starts_with(RUNS_LINUX_GAMES) {
            return None;
        }
        let known = self.0.iter().find(|tool| tool.steams_name == steams_name);
        Some(known.map_or(steams_name, Tool::key).to_string())
    }

    #[must_use]
    pub(super) fn state(&self) -> Json {
        self.0
            .iter()
            .map(|tool| {
                json!({
                    "key": tool.key(),
                    "name": tool.shown,
                    "upscales": tool.packaged_ge || tool.steams_name.starts_with(GE_NAME),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn tool_file(folder: &Path, name: &str, shown: &str, runs: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(
            folder.join(TOOL_FILE),
            format!(
                "\"compatibilitytools\"\n{{\n  \"compat_tools\"\n  {{\n    \"{name}\" // Its name\n    {{\n      \"install_path\" \".\"\n      \"display_name\" \"{shown}\"\n      \"from_oslist\" \"{runs}\"\n    }}\n  }}\n}}\n"
            ),
        )
        .unwrap();
    }

    fn offered(app_id: u32, name: &str) -> CompatTool {
        CompatTool {
            app_id,
            name: name.into(),
            runs: WINDOWS.into(),
        }
    }

    #[test]
    fn what_is_installed_is_listed_under_the_names_people_know() {
        let folder = env::temp_dir().join(format!("mars-core-compat-tools-{}", process::id()));
        let (root, sysroot) = (folder.join("Steam"), folder.join("sys"));
        assert!(!ge_is_installed(&sysroot));
        let every_user = sysroot.join(OF_EVERY_USER);
        tool_file(
            &every_user.join(PACKAGED_GE),
            "Proton-GE",
            "Proton-GE",
            WINDOWS,
        );
        tool_file(&every_user.join("runtime"), "native", "Native", "linux");
        tool_file(
            &root.join(OF_THIS_USER).join("old"),
            "GE-Proton9-1",
            "GE-Proton9-1",
            WINDOWS,
        );
        assert!(ge_is_installed(&sysroot));

        let steams: BTreeMap<String, CompatTool> = [
            ("proton_8", offered(8, "Proton 8.0-5")),
            ("proton_9", offered(9, "Proton 9.0-4")),
            ("proton_63", offered(63, "Proton 6.3-8")),
            ("proton_10", offered(10, "Proton 10.0-4")),
            ("proton_experimental", offered(1, "Proton Experimental")),
        ]
        .map(|(key, tool)| (key.to_string(), tool))
        .into();
        let installed = HashSet::from(["1", "9", "10", "63"]);
        let tools = CompatTools::installed(&root, &sysroot, &steams, &installed);
        assert_eq!(
            tools.state(),
            json!([
                {"key": "ge_proton", "name": "GE-Proton", "upscales": true},
                {"key": "proton_experimental", "name": "Proton Experimental", "upscales": false},
                {"key": "proton_10", "name": "Proton 10", "upscales": false},
                {"key": "proton_9", "name": "Proton 9", "upscales": false},
                {"key": "proton_63", "name": "Proton 6.3", "upscales": false},
                {"key": "GE-Proton9-1", "name": "GE-Proton9-1", "upscales": true},
            ])
        );
        assert_eq!(tools.steams_name(GE_KEY), Some("Proton-GE"));
        assert_eq!(tools.steams_name("proton_8"), None);
        assert_eq!(tools.key_of("Proton-GE").as_deref(), Some(GE_KEY));
        assert_eq!(tools.key_of("gone").as_deref(), Some("gone"));
        assert_eq!(tools.key_of("steamlinuxruntime_sniper"), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
