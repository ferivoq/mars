use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mars_core_proto::Kind;

use super::link::retry_pause;
use super::manifest::{self, Layer, ManifestError, Wake};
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

const PARTS: &str = r#"
wake = "while-on"

[[ui]]
name = "item"
file = "NotesItem.qml"
layer = "bar"
run = "end"

[[ui]]
name = "panel"
file = "Notes.qml"
layer = "panel"

[[ui]]
name = "popup"
file = "Popup.qml"
layer = "card"
"#;

#[test]
fn ui_parts_are_files_beside_the_manifest_on_their_layers() {
    let folder = scratch("files");
    install(&folder, "notes", PARTS);
    let installed = manifest::read_installed(&folder);
    let notes = &installed[0];
    let layers: Vec<(&str, Layer)> = notes
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.layer))
        .collect();
    assert_eq!(
        layers,
        [
            ("item", Layer::Bar(Run::End)),
            ("panel", Layer::Panel),
            ("popup", Layer::Card)
        ]
    );
    assert_eq!(notes.parts[1].file, folder.join("notes/Notes.qml"));
    assert_eq!(notes.bar(), Some(Run::End));
    let surfaces: Vec<String> = notes
        .parts
        .iter()
        .map(|part| notes.part_surface(part))
        .collect();
    assert_eq!(
        surfaces,
        ["ext.notes", "ext.notes.panel", "ext.notes.popup"]
    );
}

#[test]
fn a_ui_part_that_is_unclear_or_outside_the_manifests_folder_is_refused() {
    for (part, field) in [
        (
            "name = \"item\"\nfile = \"../Other.qml\"\nlayer = \"panel\"",
            "file",
        ),
        (
            "name = \"item\"\nfile = \"Item.js\"\nlayer = \"panel\"",
            "file",
        ),
        (
            "name = \"item\"\nfile = \"Item.qml\"\nlayer = \"bar\"",
            "run",
        ),
        (
            "name = \"item\"\nfile = \"Item.qml\"\nlayer = \"desk\"",
            "layer",
        ),
        (
            "name = \"Item\"\nfile = \"Item.qml\"\nlayer = \"panel\"",
            "name",
        ),
        ("file = \"/usr/share/Panel.qml\"\nlayer = \"panel\"", "name"),
    ] {
        let why = refusal(&format!("wake = \"while-on\"\n[[ui]]\n{part}\n"));
        assert!(why.contains(field), "{part}: {why}");
    }
}

#[test]
fn an_extension_has_one_bar_item_and_parts_of_distinct_names() {
    let two_bars = "[[ui]]\nname = \"a\"\nfile = \"A.qml\"\nlayer = \"bar\"\nrun = \"end\"\n";
    let why = refusal(&format!(
        "wake = \"while-on\"\n{two_bars}{}",
        two_bars.replace("\"a\"", "\"b\"")
    ));
    assert!(why.contains("bar"), "{why}");
    let twice = "[[ui]]\nname = \"a\"\nfile = \"A.qml\"\nlayer = \"panel\"\n";
    let why = refusal(&format!("wake = \"while-on\"\n{twice}{twice}"));
    assert!(why.contains("two"), "{why}");
}

#[test]
fn a_hook_is_one_core_has_and_names_what_it_is_narrowed_to() {
    let folder = scratch("hooks");
    install(
        &folder,
        "notes",
        "wake = \"while-on\"\n[hooks]\n\"notify.incoming\" = { apps = [\"code\"] }\n",
    );
    let installed = manifest::read_installed(&folder);
    assert_eq!(
        installed[0].hooks["notify.incoming"]["apps"],
        ["code".to_string()]
    );
    for (hooks, why_has) in [
        ("\"notify.outgoing\" = { apps = [\"code\"] }", "no hook"),
        ("\"notify.incoming\" = {}", "apps"),
        ("\"notify.incoming\" = { apps = [] }", "at least one"),
        (
            "\"notify.incoming\" = { apps = [\"code\"], urgency = [\"low\"] }",
            "urgency",
        ),
    ] {
        let why = refusal(&format!("wake = \"while-on\"\n[hooks]\n{hooks}\n"));
        assert!(why.contains(why_has), "{hooks}: {why}");
    }
    let asleep = refusal(
        "wake = \"triggers\"\n[[trigger]]\npath = \"/tmp/notes\"\n[hooks]\n\"notify.incoming\" = { apps = [\"code\"] }\n",
    );
    assert!(asleep.contains("while-on"), "{asleep}");
}

#[test]
fn an_extension_follows_core_topics_but_not_extensions() {
    let folder = scratch("follows");
    install(
        &folder,
        "notes",
        "wake = \"while-on\"\n[uses]\ntopics = [\"focus\", \"power.battery\"]\n",
    );
    let installed = manifest::read_installed(&folder);
    assert!(installed[0].follows.contains("power.battery"));
    for topic in ["ext", "ext.other.items"] {
        let why = refusal(&format!(
            "wake = \"while-on\"\n[uses]\ntopics = [\"{topic}\"]\n"
        ));
        assert!(why.contains("follow"), "{topic}: {why}");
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
ui = [{ name = "item", file = "NotesItem.qml", layer = "bar", run = "start" }]
"#,
    );
    let installed = manifest::read_installed(&folder);
    let [notes] = installed.as_slice() else {
        panic!("one extension: {installed:?}");
    };
    assert_eq!(notes.triggers, [PathBuf::from("/tmp/notes")]);
    assert_eq!(notes.topics.get("pages"), Some(&Kind::List));
    assert!(notes.uses.contains("windows.focus"));
    assert_eq!(notes.bar(), Some(Run::Start));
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
