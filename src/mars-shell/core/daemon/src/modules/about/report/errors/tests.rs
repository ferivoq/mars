use mars_redaction::PrivateWords;
use serde_json::json;

use super::super::KEPT_WORDS;
use super::*;

fn read(entries: &[Value]) -> Errors {
    let mut errors = Errors::default();
    for entry in entries {
        errors.add(&entry.to_string());
    }
    errors
}

fn alice() -> Redaction {
    let private = PrivateWords {
        users: ["alice".to_string()].into(),
        ..PrivateWords::default()
    };
    Redaction::new(&private, KEPT_WORDS)
}

#[test]
fn errors_that_differ_only_in_numbers_are_counted_as_one_with_its_newest_words() {
    let mut entries: Vec<Value> = (0..12)
        .rev()
        .map(|n| json!({"SYSLOG_IDENTIFIER": "kernel", "MESSAGE": format!("usb 1-{n}: error -71")}))
        .collect();
    entries.push(json!({"_COMM": "player", "MESSAGE": "no output"}));
    assert_eq!(
        read(&entries).lines(&alice()),
        ["12×  kernel: usb 1-11: error -71", " 1×  player: no output"]
    );
}

#[test]
fn a_line_names_nobody_and_none_of_their_files() {
    let entries = [json!({
        "SYSLOG_IDENTIFIER": "alice-sync",
        "MESSAGE": "alice@example.org: /home/alice/Letters/to Bob.odt: 192.168.1.20 refused",
    })];
    assert_eq!(
        read(&entries).lines(&alice()),
        ["1×  <user>-sync: <email>: /home/<user>/…: <ip> refused"]
    );
}

#[test]
fn only_the_first_line_of_an_entry_is_kept_without_control_characters() {
    let entries = [
        json!({"SYSLOG_IDENTIFIER": "a", "MESSAGE": "\n  Process 12 dumped core.\nStack trace"}),
        json!({"SYSLOG_IDENTIFIER": "b", "MESSAGE": [0x1b, 0x5b, 0x6d, 0x68, 0x69]}),
        json!({"SYSLOG_IDENTIFIER": ["c", "d"], "MESSAGE": "twice named"}),
        json!({"SYSLOG_IDENTIFIER": "e", "MESSAGE": null}),
        json!({"SYSLOG_IDENTIFIER": "f", "MESSAGE": "  \n"}),
    ];
    assert_eq!(
        read(&entries).lines(&alice()),
        [
            "1×  a: Process 12 dumped core.",
            "1×  b:  [mhi",
            "1×  c: twice named"
        ]
    );
}

#[test]
fn a_flood_of_different_errors_is_cut_to_the_newest_kinds() {
    let entries: Vec<Value> = (0..1000)
        .map(|n| {
            let kind = "x".repeat(n + 1);
            json!({"SYSLOG_IDENTIFIER": "app", "MESSAGE": kind})
        })
        .collect();
    let lines = read(&entries).lines(&alice());
    assert_eq!(lines.len(), MOST_KINDS_SHOWN + 1);
    assert_eq!(lines[0], "1×  app: x");
    assert_eq!(
        lines[MOST_KINDS_SHOWN],
        format!("and {} older kinds", MOST_KINDS_READ - MOST_KINDS_SHOWN)
    );
    assert!(lines[24].chars().count() < 40 + MOST_CHARS);
}

#[test]
fn an_empty_log_has_no_lines() {
    assert!(read(&[]).lines(&alice()).is_empty());
}
