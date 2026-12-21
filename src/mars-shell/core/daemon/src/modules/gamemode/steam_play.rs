use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use super::key_values;
use super::key_values::Block;
use super::key_values::Edit;
use super::key_values::Pair;
use super::key_values::Value;
use super::key_values::tabs;

const STEAM_PATH: [&str; 4] = ["InstallConfigStore", "Software", "Valve", "Steam"];
const MAPPING: &str = "CompatToolMapping";
const EVERY_OTHER_GAME: &str = "0";
const TOOL_NAME: &str = "name";
const DEFAULT_PRIORITY: &str = "75";
const HAND_INSTALLED_GE: &str = "GE-Proton";
const GE_TOOL_FILE: &str =
    "usr/share/steam/compatibilitytools.d/proton-ge-custom/compatibilitytool.vdf";
const GE_TOOL_PATH: [&str; 2] = ["compatibilitytools", "compat_tools"];

#[must_use]
pub(super) fn ge_proton(sysroot: &Path) -> Option<String> {
    let text = fs::read_to_string(sysroot.join(GE_TOOL_FILE)).ok()?;
    let tools = key_values::parse(&text)?.into_path(&text, &GE_TOOL_PATH)?;
    tools
        .pairs
        .iter()
        .find(|pair| matches!(pair.value, Value::Block(_)))
        .map(|pair| text[pair.key.clone()].to_string())
}

pub(super) struct SteamPlay {
    text: String,
    steam: Option<Block>,
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct SavedChoices {
    created_mapping: bool,
    games: BTreeMap<String, SavedTool>,
}

#[derive(Deserialize, Serialize)]
struct SavedTool {
    before: Option<String>,
    applied: String,
}

impl SavedChoices {
    fn remember(&mut self, id: &str, before: Option<&str>, tool: &str) {
        if let Some(saved) = self.games.get_mut(id)
            && before == Some(saved.applied.as_str())
        {
            tool.clone_into(&mut saved.applied);
            return;
        }
        self.games.insert(
            id.to_owned(),
            SavedTool {
                before: before.map(str::to_owned),
                applied: tool.to_owned(),
            },
        );
    }

    pub(super) fn valid(&self) -> bool {
        self.games.values().all(|saved| {
            let Some(name) = &saved.before else {
                return true;
            };
            let mut chars = name.chars();
            while let Some(c) = chars.next() {
                if c == '"' || (c == '\\' && chars.next().is_none()) {
                    return false;
                }
            }
            true
        })
    }
}

struct Choice<'a> {
    id: &'a str,
    game: &'a Block,
    whole: Range<usize>,
    tool: Range<usize>,
}

fn whole_block(text: &str, pair: &Pair, block: &Block) -> Range<usize> {
    let start = key_values::line_start(text, pair.key.start - 1);
    let after = block.close + 1;
    start..after + usize::from(text[after..].starts_with('\n'))
}

fn original_default(block: &Block, text: &str) -> bool {
    block.pairs.len() == 3
        && block
            .texts_named(text, "config")
            .next()
            .is_some_and(|range| range.is_empty())
        && block
            .texts_named(text, "priority")
            .next()
            .is_some_and(|range| &text[range] == DEFAULT_PRIORITY)
}

fn tool_block(depth: usize, key: &str, tool: &str) -> String {
    let outer = tabs(depth);
    let inner = tabs(depth + 1);
    format!(
        "{outer}\"{key}\"\n{outer}{{\n{inner}\"{TOOL_NAME}\"\t\t\"{tool}\"\n{inner}\"config\"\t\t\"\"\n{inner}\"priority\"\t\t\"{DEFAULT_PRIORITY}\"\n{outer}}}\n"
    )
}

impl SteamPlay {
    #[must_use]
    pub(super) fn parse(text: String) -> Option<SteamPlay> {
        let steam = key_values::parse(&text)?.into_path(&text, &STEAM_PATH);
        Some(SteamPlay { text, steam })
    }

    #[must_use]
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    fn mapping(&self) -> Option<&Block> {
        self.steam
            .as_ref()?
            .blocks_named(&self.text, MAPPING)
            .next()
    }

    fn choices(&self) -> Vec<Choice<'_>> {
        let Some(mapping) = self.mapping() else {
            return Vec::new();
        };
        mapping
            .pairs
            .iter()
            .filter_map(|pair| {
                let Value::Block(game) = &pair.value else {
                    return None;
                };
                let tool = game.texts_named(&self.text, TOOL_NAME).next()?;
                Some(Choice {
                    id: &self.text[pair.key.clone()],
                    game,
                    whole: whole_block(&self.text, pair, game),
                    tool,
                })
            })
            .collect()
    }

    #[must_use]
    pub(super) fn default_tool(&self) -> Option<&str> {
        self.choices()
            .into_iter()
            .find(|choice| choice.id == EVERY_OTHER_GAME)
            .map(|choice| &self.text[choice.tool])
    }

    #[must_use]
    pub(super) fn using(&self, tool: &str, saved: &mut SavedChoices) -> String {
        let Some(steam) = &self.steam else {
            return self.text.clone();
        };
        let Some(mapping) = self.mapping() else {
            saved.created_mapping = true;
            saved.remember(EVERY_OTHER_GAME, None, tool);
            let at = steam.line_start_of_close(&self.text);
            let depth = steam.depth;
            let with = format!(
                "{outer}\"{MAPPING}\"\n{outer}{{\n{entry}{outer}}}\n",
                outer = tabs(depth),
                entry = tool_block(depth + 1, EVERY_OTHER_GAME, tool),
            );
            return key_values::edited(
                &self.text,
                vec![Edit {
                    replaced: at..at,
                    with,
                }],
            );
        };
        let choices = self.choices();
        let mut edits = Vec::new();
        for choice in &choices {
            let chosen = &self.text[choice.tool.clone()];
            if chosen != tool
                && (choice.id == EVERY_OTHER_GAME || chosen.starts_with(HAND_INSTALLED_GE))
            {
                saved.remember(choice.id, Some(chosen), tool);
                edits.push(Edit {
                    replaced: choice.tool.clone(),
                    with: tool.to_owned(),
                });
            }
        }
        if !choices.iter().any(|choice| choice.id == EVERY_OTHER_GAME) {
            saved.remember(EVERY_OTHER_GAME, None, tool);
            let at = mapping.line_start_of_close(&self.text);
            edits.push(Edit {
                replaced: at..at,
                with: tool_block(mapping.depth, EVERY_OTHER_GAME, tool),
            });
        }
        key_values::edited(&self.text, edits)
    }

    #[must_use]
    pub(super) fn restored(&self, saved: &SavedChoices) -> String {
        let mut edits = Vec::new();
        for choice in self.choices() {
            let Some(previous) = saved.games.get(choice.id) else {
                continue;
            };
            if self.text[choice.tool.clone()] != previous.applied {
                continue;
            }
            if let Some(name) = &previous.before {
                edits.push(Edit {
                    replaced: choice.tool,
                    with: name.clone(),
                });
            } else if choice.id == EVERY_OTHER_GAME && original_default(choice.game, &self.text) {
                let replaced = if saved.created_mapping {
                    self.only_mapping().unwrap_or(choice.whole)
                } else {
                    choice.whole
                };
                edits.push(Edit {
                    replaced,
                    with: String::new(),
                });
            }
        }
        key_values::edited(&self.text, edits)
    }

    fn only_mapping(&self) -> Option<Range<usize>> {
        let mapping = self.mapping()?;
        if mapping.pairs.len() != 1 {
            return None;
        }
        let pair = self.steam.as_ref()?.pairs.iter().find(|pair| {
            pair.is_named(&self.text, MAPPING) && matches!(pair.value, Value::Block(_))
        })?;
        Some(whole_block(&self.text, pair, mapping))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GE: &str = "Proton-GE";
    const CONFIG: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"728880\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"proton_hotfix\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t\t\"381210\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton10-29\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"AutoUpdateWindowEnabled\"\t\t\"0\"\n\t\t\t}\n\t\t}\n\t}\n}\n";

    fn config(text: &str) -> SteamPlay {
        SteamPlay::parse(text.to_string()).unwrap()
    }

    #[test]
    fn making_it_the_default_adds_the_every_other_game_entry_and_moves_hand_installed_ge() {
        let mut saved = SavedChoices::default();
        let on = config(CONFIG).using(GE, &mut saved);
        let expected = CONFIG
            .replace("\"GE-Proton10-29\"", "\"Proton-GE\"")
            .replace(
                "\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"AutoUpdate",
                "\t\t\t\t\t}\n\t\t\t\t\t\"0\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"Proton-GE\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"75\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t\t\"AutoUpdate",
            );
        assert_eq!(on, expected);
        assert_eq!(config(&on).default_tool(), Some(GE));
        assert_eq!(config(&on).using(GE, &mut saved), on);
        assert_eq!(config(&on).restored(&saved), CONFIG);
    }

    #[test]
    fn an_other_default_is_replaced_and_other_games_choices_are_kept() {
        let with_default = CONFIG.replace("\"728880\"", "\"0\"");
        let mut saved = SavedChoices::default();
        let on = config(&with_default).using(GE, &mut saved);
        assert_eq!(config(&on).default_tool(), Some(GE));
        assert_eq!(config(&on).restored(&saved), with_default);
        let changed = on.replacen(GE, "proton_experimental", 1);
        assert_eq!(
            config(&changed).restored(&saved),
            with_default.replace("proton_hotfix", "proton_experimental")
        );
    }

    #[test]
    fn turning_off_keeps_a_later_per_game_pick_and_a_customized_default() {
        let mut saved = SavedChoices::default();
        let on = config(CONFIG).using(GE, &mut saved);
        let changed = on
            .replacen(GE, "proton_experimental", 1)
            .replace("\"75\"", "\"250\"");
        assert_eq!(config(&changed).restored(&saved), changed);
    }

    #[test]
    fn a_default_chosen_before_mars_is_not_owned_by_mars() {
        let with_default = CONFIG
            .replace("\"728880\"", "\"0\"")
            .replace("proton_hotfix", GE);
        let mut saved = SavedChoices::default();
        let on = config(&with_default).using(GE, &mut saved);
        assert_eq!(config(&on).restored(&saved), with_default);
    }

    #[test]
    fn a_steam_block_without_a_mapping_gets_one() {
        let text = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let mut saved = SavedChoices::default();
        let on = config(text).using(GE, &mut saved);
        assert_eq!(config(&on).default_tool(), Some(GE));
        assert!(on.contains("\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"0\"\n"));
        assert_eq!(config(&on).restored(&saved), text);
    }

    #[test]
    fn the_ge_tool_is_named_by_its_own_file() {
        let root =
            std::env::temp_dir().join(format!("mars-core-steam-play-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        assert_eq!(ge_proton(&root), None);
        let file = root.join(GE_TOOL_FILE);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(
            &file,
            "\"compatibilitytools\"\n{\n  \"compat_tools\"\n  {\n    \"Proton-GE\" // Internal name of this tool\n    {\n      \"install_path\" \".\"\n      \"display_name\" \"Proton-GE\"\n    }\n  }\n}\n",
        )
        .unwrap();
        assert_eq!(ge_proton(&root).as_deref(), Some(GE));
        fs::remove_dir_all(&root).unwrap();
    }
}
