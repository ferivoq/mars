use std::collections::BTreeMap;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::app_info_shards;
use super::binary_values;
use super::binary_values::Reader;
use super::binary_values::Value;

const MAGIC_WITH_KEY_TABLE: u32 = 0x0756_4429;
const LINUX: &str = "linux";
const RECORD_HEADER_BYTES: usize = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppInfo {
    pub kind: String,
    pub icon: String,
    pub systems: String,
    pub compat_tools: BTreeMap<String, CompatTool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompatTool {
    pub app_id: u32,
    pub name: String,
    pub runs: String,
}

impl AppInfo {
    #[must_use]
    pub fn has_a_linux_build(&self) -> bool {
        self.systems.split(',').any(|system| system.trim() == LINUX)
    }

    fn take(&mut self, path: &[&str], value: Value) {
        match (path, value) {
            (["appinfo", "common", "type"], Value::Text(kind)) => self.kind = kind,
            (["appinfo", "common", "icon"], Value::Text(icon)) => self.icon = icon,
            (["appinfo", "common", "oslist"], Value::Text(systems)) => self.systems = systems,
            (["appinfo", "extended", "compat_tools", tool, field], value) => {
                self.take_tool(tool, field, value);
            }
            _ => {}
        }
    }

    fn take_tool(&mut self, tool: &str, field: &str, value: Value) {
        let tool = self.compat_tools.entry(tool.to_string()).or_default();
        match (field, value) {
            ("appid", Value::Number(app_id)) => tool.app_id = app_id,
            ("display_name", Value::Text(name)) => tool.name = name,
            ("from_oslist", Value::Text(systems)) => tool.runs = systems,
            _ => {}
        }
    }
}

#[must_use]
pub fn of_every_app(root: &Path) -> HashMap<String, AppInfo> {
    let cache = root.join("appcache");
    fs::read(cache.join("appinfo.vdf"))
        .ok()
        .and_then(|bytes| apps(&bytes))
        .unwrap_or_else(|| app_info_shards::of_every_app(&cache.join("appinfo")))
}

fn apps(bytes: &[u8]) -> Option<HashMap<String, AppInfo>> {
    let mut records = Reader::starting_at(bytes, 0);
    if records.u32()? != MAGIC_WITH_KEY_TABLE {
        return None;
    }
    let _universe = records.u32()?;
    let keys = key_names(bytes, usize::try_from(records.u64()?).ok()?)?;
    let mut found = HashMap::new();
    loop {
        let app_id = records.u32()?;
        if app_id == 0 {
            return Some(found);
        }
        let size = records.index()?;
        let record = records.take(size)?;
        if let Some(info) = of_values(Reader::starting_at(record, RECORD_HEADER_BYTES), &keys) {
            found.insert(app_id.to_string(), info);
        }
    }
}

fn key_names(bytes: &[u8], at: usize) -> Option<Vec<String>> {
    let mut table = Reader::starting_at(bytes, at);
    let count = table.u32()?;
    (0..count).map(|_| table.text()).collect()
}

#[must_use]
pub(super) fn of_values(mut values: Reader<'_>, keys: &[String]) -> Option<AppInfo> {
    let mut info = AppInfo::default();
    binary_values::each_value(&mut values, keys, &mut Vec::new(), &mut |path, value| {
        info.take(path, value);
    })?;
    Some(info)
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use mars_core_testkit::steam_app_info::App;
    use mars_core_testkit::steam_app_info::Tool;
    use mars_core_testkit::steam_app_info::encoded;
    use mars_core_testkit::steam_app_info::encoded_shard;

    use super::*;

    #[test]
    fn kind_and_icon_come_from_each_apps_common_section() {
        let found = apps(&encoded(&[
            App::new(70, "Game", "aa11"),
            App::new(1_493_710, "Tool", "bb22"),
        ]))
        .unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(
            found["70"],
            AppInfo {
                kind: "Game".into(),
                icon: "aa11".into(),
                systems: "windows".into(),
                compat_tools: BTreeMap::new(),
            }
        );
        assert_eq!(found["1493710"].kind, "Tool");
    }

    #[test]
    fn a_linux_build_and_the_protons_steam_offers_are_told() {
        let found = apps(&encoded(&[
            App::new(70, "Game", "").for_systems("windows, linux"),
            App::new(80, "Game", "").for_systems("windows"),
            App::new(891_390, "Tool", "").offering(&[Tool {
                key: "proton_9",
                app_id: 2_805_730,
                name: "Proton 9.0-4",
                runs: "windows",
            }]),
        ]))
        .unwrap();
        assert!(found["70"].has_a_linux_build());
        assert!(!found["80"].has_a_linux_build());
        assert_eq!(
            found["891390"].compat_tools["proton_9"],
            CompatTool {
                app_id: 2_805_730,
                name: "Proton 9.0-4".into(),
                runs: "windows".into(),
            }
        );
    }

    #[test]
    fn a_file_of_another_format_version_names_no_apps() {
        let mut bytes = encoded(&[App::new(70, "Game", "aa11")]);
        bytes[0] = 0x28;
        assert_eq!(apps(&bytes), None);
    }

    #[test]
    fn a_file_cut_short_names_no_apps() {
        let bytes = encoded(&[App::new(70, "Game", "aa11")]);
        assert_eq!(apps(&bytes[..bytes.len() / 2]), None);
    }

    #[test]
    fn the_shards_are_read_when_steam_has_moved_to_them() {
        let root = env::temp_dir().join(format!("mars-core-app-info-shards-{}", process::id()));
        let shards = root.join("appcache/appinfo");
        fs::create_dir_all(&shards).unwrap();
        for (file, app) in [
            ("appinfo_00.vdf", App::new(70, "Game", "aa11")),
            ("appinfo_ff.vdf", App::new(80, "Tool", "bb22")),
        ] {
            fs::write(shards.join(file), encoded_shard(&[app])).unwrap();
        }
        let found = of_every_app(&root);
        assert_eq!(found["70"].kind, "Game");
        assert_eq!(found["80"].kind, "Tool");
        fs::remove_dir_all(root).unwrap();
    }
}
