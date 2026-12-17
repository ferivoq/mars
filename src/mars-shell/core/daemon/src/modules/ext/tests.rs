use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mars_core_proto::Kind;

use super::link::retry_pause;
use super::manifest::{self, ManifestError, Wake};
use crate::modules::bar::Run;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mars-core-ext-{}-{name}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn install(folder: &Path, id: &str, text: &str) {
    let dir = folder.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(manifest::FILE), text).unwrap();
}

const CLAUDE: &str = r#"
name = "Claude"
wake = "triggers"
commands = ["jump", "mark_seen"]

[[trigger]]
path = "/tmp/sessions"

[topics]
sessions = "list"
summary = "state"

[uses]
commands = ["windows.focus"]
"#;

#[test]
fn a_manifest_names_its_topics_commands_and_what_it_uses() {
    let folder = scratch("whole");
    install(&folder, "claude", CLAUDE);
    let installed = manifest::read_installed(&folder);
    let [claude] = installed.as_slice() else {
        panic!("one extension: {installed:?}");
    };
    assert_eq!(claude.name, "Claude");
    assert_eq!(claude.wake, Wake::Triggers);
    assert_eq!(claude.triggers, [PathBuf::from("/tmp/sessions")]);
    assert_eq!(claude.topics.get("sessions"), Some(&Kind::List));
    assert_eq!(claude.topics.get("summary"), Some(&Kind::State));
    assert_eq!(claude.topic("sessions"), "ext.claude.sessions");
    assert!(claude.commands.contains("jump"));
    assert!(claude.uses.contains("windows.focus"));
}

#[test]
fn a_broken_manifest_leaves_only_its_own_extension_out() {
    let folder = scratch("broken");
    install(&folder, "claude", CLAUDE);
    install(&folder, "weather", "wake = \"sometimes\"\n");
    install(&folder, "Bad_Id", "wake = \"while-on\"\n");
    let ids: Vec<String> = manifest::read_installed(&folder)
        .into_iter()
        .map(|manifest| manifest.id)
        .collect();
    assert_eq!(ids, ["claude"]);
}

static NEXT_REFUSAL: AtomicUsize = AtomicUsize::new(0);

fn refusal(text: &str) -> String {
    let folder = scratch(&format!(
        "refusal-{}",
        NEXT_REFUSAL.fetch_add(1, Ordering::Relaxed)
    ));
    install(&folder, "probe", text);
    match manifest::read(&folder.join("probe").join(manifest::FILE), "probe") {
        Err(ManifestError::Invalid { why, .. }) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_extension_may_not_use_another_extensions_commands_or_bare_names() {
    let other = refusal("wake = \"while-on\"\n[uses]\ncommands = [\"ext.weather.refresh\"]\n");
    assert!(other.contains("ext.weather.refresh"), "{other}");
    let bare = refusal("wake = \"while-on\"\n[uses]\ncommands = [\"focus\"]\n");
    assert!(bare.contains("focus"), "{bare}");
}

#[test]
fn waking_on_triggers_needs_a_trigger_and_topics_are_state_or_list() {
    assert!(refusal("wake = \"triggers\"\n").contains("names none"));
    let stream = refusal("wake = \"while-on\"\n[topics]\nlevel = \"stream\"\n");
    assert!(stream.contains("level"), "{stream}");
    let relative = refusal("wake = \"triggers\"\n[[trigger]]\npath = \"sessions\"\n");
    assert!(relative.contains("sessions"), "{relative}");
}

#[test]
fn a_trigger_under_home_is_found_there() {
    let folder = scratch("home");
    install(
        &folder,
        "claude",
        "wake = \"triggers\"\n[[trigger]]\npath = \"~/.claude/sessions\"\n",
    );
    let installed = manifest::read_installed(&folder);
    let home = crate::util::xdg::home();
    assert_eq!(installed[0].triggers, [home.join(".claude/sessions")]);
}

#[test]
fn a_bar_item_and_a_panel_are_files_beside_the_manifest() {
    let folder = scratch("files");
    install(
        &folder,
        "notes",
        "wake = \"while-on\"\n[bar]\nitem = \"NotesItem.qml\"\nrun = \"end\"\n[panel]\nfile = \"Notes.qml\"\n",
    );
    let installed = manifest::read_installed(&folder);
    let bar = installed[0].bar.as_ref().unwrap();
    assert_eq!(bar.file, folder.join("notes/NotesItem.qml"));
    assert_eq!(bar.run, Run::End);
    assert_eq!(installed[0].panel, Some(folder.join("notes/Notes.qml")));
}

#[test]
fn a_bar_item_or_panel_outside_the_manifests_folder_is_refused() {
    for (text, field) in [
        (
            "[bar]\nitem = \"../Other.qml\"\nrun = \"end\"\n",
            "bar.item",
        ),
        ("[bar]\nitem = \"Item.js\"\nrun = \"end\"\n", "bar.item"),
        ("[bar]\nitem = \"Item.qml\"\n", "bar.run"),
        ("[panel]\nfile = \"/usr/share/Panel.qml\"\n", "panel.file"),
        ("[panel]\n", "panel.file"),
    ] {
        let why = refusal(&format!("wake = \"while-on\"\n{text}"));
        assert!(why.contains(field), "{text}: {why}");
    }
}

#[test]
fn a_manifests_tables_may_be_written_inline() {
    let folder = scratch("inline");
    install(
        &folder,
        "notes",
        r#"
wake = "triggers"
trigger = [{ path = "/tmp/notes" }]
topics = { pages = "list" }
uses = { commands = ["windows.focus"] }
bar = { item = "NotesItem.qml", run = "start" }
panel = { file = "Notes.qml" }
"#,
    );
    let installed = manifest::read_installed(&folder);
    let [notes] = installed.as_slice() else {
        panic!("one extension: {installed:?}");
    };
    assert_eq!(notes.triggers, [PathBuf::from("/tmp/notes")]);
    assert_eq!(notes.topics.get("pages"), Some(&Kind::List));
    assert!(notes.uses.contains("windows.focus"));
    assert_eq!(notes.bar.as_ref().map(|bar| bar.run), Some(Run::Start));
    assert_eq!(notes.panel, Some(folder.join("notes/Notes.qml")));
}

#[test]
fn a_trigger_that_isnt_a_table_is_refused() {
    let why = refusal("wake = \"triggers\"\ntrigger = [\"/tmp/notes\"]\n");
    assert!(why.contains("trigger"), "{why}");
}

#[test]
fn a_failing_extension_waits_longer_each_time_up_to_five_minutes() {
    assert_eq!(retry_pause(0), Duration::ZERO);
    assert_eq!(retry_pause(1), Duration::from_secs(1));
    assert_eq!(retry_pause(2), Duration::from_secs(5));
    assert_eq!(retry_pause(5), Duration::from_mins(5));
    assert_eq!(retry_pause(50), Duration::from_mins(5));
}
