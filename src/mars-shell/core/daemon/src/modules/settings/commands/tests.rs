use std::path::Path;

use serde_json::json;

use super::super::learn_block::{Piece, Span, Tint};
use super::*;

const ANY: fn(&str) -> bool = |_| true;

fn script(name: &str, text: &str) -> TextFile {
    TextFile {
        name: name.into(),
        text: text.into(),
    }
}

fn from_scripts(scripts: &[TextFile]) -> Learned {
    learned("", scripts, ANY)
}

fn only_command(learned: &Learned) -> &Command {
    assert_eq!(learned.groups.len(), 1);
    assert_eq!(learned.groups[0].commands.len(), 1);
    &learned.groups[0].commands[0]
}

fn said(command: &Command) -> Vec<(&str, &str)> {
    command
        .usages
        .iter()
        .map(|usage| (usage.line.as_str(), usage.description.as_str()))
        .collect()
}

#[test]
fn a_tagged_script_lists_its_usages_until_the_block_ends() {
    let power = script(
        "mars-power",
        "#!/bin/sh\n# Battery and power.\n# learn: This computer: Change the power mode\n\
         #   mars-power mode NAME   low-power, quiet\n\
         #                          or balanced\n\
         #   mars-power full-once   Charge to 100% once\n\
         #   search: battery charging\n\
         # Also, for scripts:\n\
         #   mars-power raw   not listed\n",
    );
    let learned = from_scripts(&[power]);
    assert_eq!(learned.groups[0].name, "This computer");
    let command = only_command(&learned);
    assert_eq!(command.name, "mars-power");
    assert_eq!(command.summary, "Change the power mode");
    assert_eq!(command.search, "battery charging");
    assert_eq!(
        said(command),
        [
            ("mars-power mode NAME", "low-power, quiet or balanced"),
            ("mars-power full-once", "Charge to 100% once"),
        ]
    );
}

#[test]
fn a_docstring_block_reads_as_a_comment_block_does() {
    let log = script(
        "mars-sleep-log",
        "#!/usr/bin/env python3\n\"\"\"What each sleep cost.\n\n\
         learn: This computer: See what each sleep cost\n  mars-sleep-log     The last 15\n  mars-sleep-log COUNT   As many as you ask for\n\n\"\"\"\n",
    );
    assert_eq!(
        said(only_command(&from_scripts(&[log]))),
        [
            ("mars-sleep-log", "The last 15"),
            ("mars-sleep-log COUNT", "As many as you ask for"),
        ]
    );
}

#[test]
fn what_is_typed_stops_at_the_first_word_to_fill_in() {
    let link = script(
        "mars-link",
        "# learn: Phone and dictation: Send files\n\
         #   mars-link send --to NAME FILE   To that device\n\
         #   mars-link status   What is linked\n",
    );
    let learned = from_scripts(&[link]);
    assert_eq!(
        only_command(&learned).usages[0].pieces,
        [
            Piece {
                text: "mars-link send --to ".into(),
                blank: false
            },
            Piece {
                text: "name ".into(),
                blank: true
            },
            Piece {
                text: "file".into(),
                blank: true
            },
        ]
    );
    assert_eq!(
        learned.typed("mars-link", 0).as_deref(),
        Some("mars-link send --to ")
    );
    assert_eq!(
        learned.typed("mars-link", 1).as_deref(),
        Some("mars-link status")
    );
    assert_eq!(learned.typed("mars-link", 2), None);
    assert_eq!(learned.typed("rm", 0), None);
}

#[test]
fn an_alias_of_a_tagged_script_takes_its_place_under_the_alias_name() {
    let update = script(
        "mars-update",
        "# learn: Apps and updates: Update everything\n#   update   Asks first\n",
    );
    let learned = learned("alias update=mars-update\n", &[update], ANY);
    let command = only_command(&learned);
    assert_eq!(command.name, "update");
    assert_eq!(command.runs, "mars-update");
    assert_eq!(said(command), [("update", "Asks first")]);
}

#[test]
fn the_block_above_an_alias_is_the_aliases_own() {
    let aliases = "# learn: Files: Read a text file\n\
                   #   cat FILE   With colours\n\
                   #   runs: bat, a newer cat\n\
                   #   sample: cat notes.txt\n\
                   #   prints: [dim 1]  Milk [and] bread\n\
                   alias cat='bat'\n\
                   alias open='xdg-open'\n";
    let learned = learned(aliases, &[], ANY);
    let command = only_command(&learned);
    assert_eq!(command.name, "cat");
    assert_eq!(command.runs, "bat, a newer cat");
    assert_eq!(command.sample.command, "cat notes.txt");
    assert_eq!(
        command.sample.prints,
        [[
            Span {
                text: "1".into(),
                tint: Tint::Dim
            },
            Span {
                text: "  Milk [and] bread".into(),
                tint: Tint::Plain
            },
        ]]
    );
}

#[test]
fn a_program_is_listed_only_while_it_is_installed() {
    let aliases = "# learn: Files: Edit a text file\n#   micro FILE   Ctrl+Q closes\n#   program: micro\n\n\
                   alias open='xdg-open'\n";
    let installed = learned(aliases, &[], |program| program == "micro");
    assert_eq!(only_command(&installed).name, "micro");
    assert_eq!(only_command(&installed).runs, "");
    assert_eq!(learned(aliases, &[], |_| false).groups, []);
}

#[test]
fn an_unlisted_script_is_left_out_under_its_own_name_and_an_aliass() {
    let commit = script(
        "mars-commit",
        "# learn: Git: Commit\n#   unlisted\n#   gctm MINUTES   dated then\n",
    );
    assert_eq!(
        learned("alias gctm='mars-commit'\n", &[commit], ANY).groups,
        []
    );
}

#[test]
fn groups_come_in_their_own_order_and_new_ones_last() {
    let scripts = [
        script("a", "# learn: Something new: Do it\n"),
        script("b", "# learn: For scripts: Open a panel\n"),
        script("c", "# learn: Files: Find a file\n"),
    ];
    let learned = from_scripts(&scripts);
    let names: Vec<&str> = learned.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Files", "For scripts", "Something new"]);
}

#[test]
fn the_terminals_keys_are_read_from_their_own_block() {
    let aliases = "alias a='b'\n# learn-keys:\n#   Ctrl+R   Search what you typed\n#   →        Accept\n\n#   Tab   not a key any more\n";
    assert_eq!(
        learned(aliases, &[], ANY).keys,
        [
            TerminalKey {
                caps: vec!["Ctrl".into(), "R".into()],
                does: "Search what you typed".into()
            },
            TerminalKey {
                caps: vec!["→".into()],
                does: "Accept".into()
            },
        ]
    );
}

#[test]
fn a_block_speaks_only_for_the_alias_right_under_it() {
    let update = script("mars-update", "# learn: Apps and updates: Update\n");
    let aliases = "# learn: Files: Not this one's\n#   update   Its own words win\nalias update=mars-update\n\
                   alias ll='ls -la'\n\
                   # learn: Files: Its alias went away\n#   gone   Nothing\n\n\
                   alias la='ls -a'\n";
    let learned = learned(aliases, &[update], ANY);
    assert_eq!(only_command(&learned).summary, "Update");
}

#[test]
fn an_unlisted_block_in_the_alias_files_is_left_out() {
    let aliases = "# learn: Files: Hidden\n#   ll   All\n#   unlisted\nalias ll='ls -la'\n\
                   # learn: Files: Hidden too\n#   micro   Edit\n#   program: micro\n#   unlisted\n";
    assert_eq!(learned(aliases, &[], ANY).groups, []);
}

#[test]
fn a_block_without_usages_or_a_sample_shows_the_bare_command() {
    let bare = script("mars-bare", "# learn: Files: Do it\n");
    let learned = from_scripts(&[bare]);
    let command = only_command(&learned);
    assert_eq!(said(command), [("mars-bare", "")]);
    assert_eq!(command.sample.command, "mars-bare");
}

#[test]
fn the_reply_keeps_the_shape_the_page_reads() {
    let cd = "# learn: Files: Go to a folder\n#   cd FOLDER   Go\n#   sample: cd pic\n\
              #   prints: [red x] [blue Pictures]\n#   prints:\n#   ends-in: Pictures\nalias cd='z'\n";
    let learned = learned(cd, &[], ANY);
    assert_eq!(
        serde_json::to_value(&learned.groups).unwrap(),
        json!([{ "name": "Files", "commands": [{
            "name": "cd",
            "summary": "Go to a folder",
            "search": "",
            "runs": "z",
            "usages": [{
                "usage": "cd FOLDER",
                "pieces": [{ "text": "cd ", "blank": false }, { "text": "folder", "blank": true }],
                "description": "Go"
            }],
            "sample": {
                "command": "cd pic",
                "prints": [
                    [{ "text": "[red x] ", "tint": "plain" }, { "text": "Pictures", "tint": "blue" }],
                    []
                ],
                "ends_in": "Pictures"
            }
        }] }])
    );
}

fn shipped() -> Learned {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../..");
    let texts = |folder: &str| -> Vec<TextFile> {
        let mut files: Vec<TextFile> = std::fs::read_dir(root.join(folder))
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.unwrap();
                Some(TextFile {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    text: std::fs::read_to_string(entry.path()).ok()?,
                })
            })
            .collect();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        files
    };
    let aliases = texts("zsh/.oh-my-zsh/custom");
    learned(&aliases[0].text, &texts("mars/.local/share/mars/bin"), ANY)
}

#[test]
fn every_command_mars_ships_is_in_a_known_group_and_each_usage_says_what_it_does() {
    let learned = shipped();
    let names: Vec<&str> = learned.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, GROUPS);
    for command in learned.groups.iter().flat_map(|group| &group.commands) {
        assert!(!command.summary.ends_with('.'), "{}", command.summary);
        for usage in &command.usages {
            assert!(!usage.description.is_empty(), "{}", usage.line);
            let swallowed = usage
                .description
                .split_whitespace()
                .find(|w| w.ends_with(':'));
            assert_eq!(swallowed, None, "{}", usage.line);
            assert!(!usage.typed().trim().is_empty(), "{}", usage.line);
            assert!(
                usage.line.starts_with(&command.name),
                "{} under {}",
                usage.line,
                command.name
            );
        }
        assert!(
            command.sample.command.starts_with(&command.name),
            "{}",
            command.name
        );
    }
    assert!(!learned.keys.is_empty());
}

#[test]
fn the_shipped_words_find_the_battery_and_leave_out_what_only_scripts_run() {
    let learned = shipped();
    let commands: Vec<&Command> = learned.groups.iter().flat_map(|g| &g.commands).collect();
    let about_the_battery: Vec<&str> = commands
        .iter()
        .filter(|command| format!("{} {}", command.summary, command.search).contains("battery"))
        .map(|command| command.name.as_str())
        .collect();
    assert_eq!(about_the_battery, ["mars-power", "mars-sleep-log"]);
    for left_out in ["gctm", "mars-helper-git-date-commit", "mars-game"] {
        assert!(
            commands.iter().all(|command| command.name != left_out),
            "{left_out}"
        );
    }
}
