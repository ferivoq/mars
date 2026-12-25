use super::key_values;
use super::key_values::Block;
use super::key_values::Edit;
use super::key_values::tabs;
use super::launch_options;

const STEAM_PATH: [&str; 4] = ["UserLocalConfigStore", "Software", "Valve", "Steam"];
const APPS: &str = "apps";
const LAUNCH_OPTIONS: &str = "LaunchOptions";

fn new_app(app_id: &str, depth: usize) -> String {
    let outer = tabs(depth);
    let inner = tabs(depth + 1);
    let options = launch_options::with_mars_game("");
    format!(
        "{outer}\"{app_id}\"\n{outer}{{\n{inner}\"{LAUNCH_OPTIONS}\"\t\t\"{options}\"\n{outer}}}\n"
    )
}

pub(super) struct LocalConfig {
    text: String,
    steam: Option<Block>,
}

impl LocalConfig {
    #[must_use]
    pub(super) fn parse(text: String) -> Option<LocalConfig> {
        let root = key_values::parse(&text)?;
        let steam = root.into_path(&text, &STEAM_PATH);
        Some(LocalConfig { text, steam })
    }

    #[must_use]
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub(super) fn has_games(&self) -> bool {
        self.steam.is_some()
    }

    fn apps(&self) -> Option<&Block> {
        self.steam.as_ref()?.blocks_named(&self.text, APPS).next()
    }

    #[must_use]
    pub(super) fn launch_options(&self, app_id: &str) -> Option<&str> {
        let options = self
            .apps()?
            .blocks_named(&self.text, app_id)
            .find_map(|app| app.texts_named(&self.text, LAUNCH_OPTIONS).next())?;
        Some(&self.text[options])
    }

    #[must_use]
    pub(super) fn with_mars_game(&self, games: &[String]) -> String {
        let Some(steam) = &self.steam else {
            return self.text.clone();
        };
        let Some(apps) = self.apps() else {
            return self.with_new_apps(steam, games);
        };
        let mut edits = Vec::new();
        let mut new_apps = Vec::new();
        for app_id in games {
            let mut has_a_block = false;
            for app in apps.blocks_named(&self.text, app_id) {
                has_a_block = true;
                edits.push(self.app_edit(app));
            }
            if !has_a_block {
                new_apps.push(new_app(app_id, apps.depth));
            }
        }
        if !new_apps.is_empty() {
            let at = apps.line_start_of_close(&self.text);
            edits.push(Edit {
                replaced: at..at,
                with: new_apps.concat(),
            });
        }
        key_values::edited(&self.text, edits)
    }

    fn with_new_apps(&self, steam: &Block, games: &[String]) -> String {
        let outer = tabs(steam.depth);
        let entries: String = games
            .iter()
            .map(|app_id| new_app(app_id, steam.depth + 1))
            .collect();
        let at = steam.line_start_of_close(&self.text);
        let added = Edit {
            replaced: at..at,
            with: format!("{outer}\"{APPS}\"\n{outer}{{\n{entries}{outer}}}\n"),
        };
        key_values::edited(&self.text, vec![added])
    }

    fn app_edit(&self, app: &Block) -> Edit {
        if let Some(options) = app.texts_named(&self.text, LAUNCH_OPTIONS).next() {
            let with = launch_options::with_mars_game(&self.text[options.clone()]);
            return Edit {
                replaced: options,
                with,
            };
        }
        let fresh = launch_options::with_mars_game("");
        let at = app.line_start_of_close(&self.text);
        Edit {
            replaced: at..at,
            with: format!("{}\"{LAUNCH_OPTIONS}\"\t\t\"{fresh}\"\n", tabs(app.depth)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "\"UserLocalConfigStore\"\n{\n\t\"apps\"\n\t{\n\t\t\"70\"\t\t\"elsewhere\"\n\t}\n\t\"software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"70\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1528825254\"\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-console \\\"%command%\\\"\"\n\t\t\t\t\t}\n\t\t\t\t\t\"80\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"cloud\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\"last_sync_state\"\t\t\"synchronized\"\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"Sync\"\t\t\"1\"\n\t\t\t}\n\t\t}\n\t}\n}\n";

    fn games(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_string()).collect()
    }

    fn config(text: &str) -> LocalConfig {
        LocalConfig::parse(text.to_string()).unwrap()
    }

    #[test]
    fn launch_options_are_read_from_the_steam_apps_block_whatever_its_keys_case() {
        let read = config(CONFIG);
        assert_eq!(
            read.launch_options("70"),
            Some("-console \\\"%command%\\\"")
        );
        assert_eq!(read.launch_options("80"), None);
        assert_eq!(read.launch_options("90"), None);
    }

    #[test]
    fn setting_up_edits_options_adds_them_and_adds_missing_apps_and_keeps_the_rest() {
        let after = config(CONFIG).with_mars_game(&games(&["70", "80", "90", "100"]));
        let expected = CONFIG
            .replace(
                "\"-console \\\"%command%\\\"\"",
                "\"-console \\\"mars-game %command%\\\"\"",
            )
            .replace(
                "\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t}\n",
                "\t\t\t\t\t\t}\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"mars-game %command%\"\n\t\t\t\t\t}\n\t\t\t\t\t\"90\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"mars-game %command%\"\n\t\t\t\t\t}\n\t\t\t\t\t\"100\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"mars-game %command%\"\n\t\t\t\t\t}\n\t\t\t\t}\n",
            );
        assert_eq!(after, expected);

        let again = config(&after);
        for app_id in ["70", "80", "90", "100"] {
            let options = again.launch_options(app_id).unwrap();
            assert!(
                options.contains("mars-game %command%"),
                "{app_id}: {options}"
            );
        }
        assert_eq!(again.with_mars_game(&games(&["70", "80"])), after);
    }

    #[test]
    fn a_file_that_does_not_parse_is_not_read() {
        for broken in [
            "\"UserLocalConfigStore\"\n{\n\t\"a\"\t\t\"b\"\n",
            "\"UserLocalConfigStore\"\n{\n\t\"a\n}\n",
            "}\n",
        ] {
            assert!(LocalConfig::parse(broken.to_string()).is_none(), "{broken}");
        }
    }

    #[test]
    fn an_account_that_never_played_gets_an_apps_block() {
        let text = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let after = config(&config(text).with_mars_game(&games(&["70", "80"])));
        for app_id in ["70", "80"] {
            assert_eq!(after.launch_options(app_id), Some("mars-game %command%"));
        }
        assert_eq!(after.with_mars_game(&games(&["70", "80"])), after.text());
    }

    #[test]
    fn a_file_without_steams_own_block_is_left_as_it_is() {
        let text = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t}\n}\n";
        assert!(!config(text).has_games());
        assert_eq!(config(text).with_mars_game(&games(&["70"])), text);
    }
}
