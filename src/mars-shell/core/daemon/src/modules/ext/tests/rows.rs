use super::*;
use crate::modules::ext::link::STOPPED_AFTER_FAILURES;
use crate::modules::ext::opening;
use crate::modules::ext::row_status::Line;

const MAIL: &str = r#"
name = "Mail"
wake = "while-on"
commands = ["sign_in"]

[topics]
status = "state"
"#;
const MAIL_STATUS: &str = "ext.mail.status";

impl Linked {
    async fn rows_once(&mut self, wanted: impl Fn(&Value) -> bool) -> Value {
        let wanted_rows = self.news.wait_for(|rows| wanted(&rows.shown()));
        time::timeout(Duration::from_mins(10), wanted_rows)
            .await
            .unwrap()
            .unwrap()
            .shown()
    }

    async fn accepted_eventually(&self) -> UnixStream {
        time::timeout(Duration::from_mins(10), self.listener.accept())
            .await
            .unwrap()
            .unwrap()
            .0
    }
}

fn mail(name: &str) -> (Hub, Linked) {
    let folder = scratch(name);
    install(&folder, "mail", MAIL);
    let hub = Hub::new(&options());
    let topics = vec![(MAIL_STATUS.to_string(), Kind::State)];
    let linked = linked(&hub, &folder, topics);
    (hub, linked)
}

fn commands() -> BTreeSet<String> {
    BTreeSet::from(["sign_in".to_string()])
}

#[tokio::test]
async fn a_row_says_what_its_running_extension_publishes_as_its_status() {
    let (_hub, mut linked) = mail("row-line");
    let mut program = linked.accepted().await;
    let status = json!({
        "text": "Sign in to finish",
        "needs_you": true,
        "button": {"label": "Sign In", "verb": "sign_in"},
    });
    publish(&mut program, "status", status.clone()).await;
    let said = linked.rows_once(|rows| !rows["mail"].is_null()).await;
    assert_eq!(said, json!({"mail": {"stopped": false, "line": status}}));
    drop(program);
    let after = linked.rows_once(|rows| rows["mail"].is_null()).await;
    assert_eq!(after, json!({}));
    linked.ended().await;
}

#[test]
fn a_status_line_is_one_short_line_and_its_button_runs_only_its_own_command() {
    let long = "word ".repeat(100);
    let read = |value: Value| Line::read(&value, &commands());
    assert_eq!(read(json!({"working": 2})), None);
    assert_eq!(read(json!({"text": " \n\u{200b}\u{202e} "})), None);
    assert_eq!(
        read(json!({"text": "Two\nlines"})),
        read(json!({"text": "Two lines"}))
    );
    assert_eq!(
        read(json!({"text": long})),
        read(json!({"text": &long[..80]}))
    );
    let foreign = json!({"text": "Late", "button": {"label": "Go", "verb": "session.poweroff"}});
    assert_eq!(read(foreign), read(json!({"text": "Late"})));
}

#[tokio::test(start_paused = true)]
async fn an_extension_that_keeps_stopping_is_said_to_have_stopped_until_it_stays_up() {
    let (_hub, mut linked) = mail("row-stopped");
    for _ in 0..4 {
        drop(linked.accepted_eventually().await);
    }
    let stopped = linked
        .rows_once(|rows| rows["mail"]["stopped"] == true)
        .await;
    assert_eq!(stopped, json!({"mail": {"stopped": true, "line": null}}));
    let _program = linked.accepted_eventually().await;
    let up = linked.rows_once(|rows| rows["mail"].is_null()).await;
    assert_eq!(up, json!({}));
    linked.ended().await;
}

#[tokio::test(start_paused = true)]
async fn an_extension_run_by_triggers_is_never_said_to_have_stopped() {
    let folder = scratch("row-triggers");
    let inbox = folder.join("inbox");
    let manifest = format!(
        "wake = \"triggers\"\n[[trigger]]\npath = \"{}\"\n",
        inbox.display()
    );
    install(&folder, "mail", &manifest);
    let mut linked = linked(&Hub::new(&options()), &folder, Vec::new());
    for _ in 0..=STOPPED_AFTER_FAILURES {
        let program = linked.accepted_eventually().await;
        fs::write(inbox.join("new"), "").unwrap();
        time::sleep(BRIEFLY).await;
        drop(program);
    }
    let _program = linked.accepted_eventually().await;
    assert_eq!(linked.news.borrow_and_update().shown(), json!({}));
    linked.ended().await;
}

#[test]
fn only_an_extension_waking_on_devices_names_its_devices() {
    let refused = refusal("wake = \"while-on\"\ndevices = \"Galaxy Buds\"\n");
    assert!(refused.contains("devices"), "{refused}");
}

fn manifest_of(name: &str, id: &str, text: &str) -> Arc<Manifest> {
    let folder = scratch(name);
    install(&folder, id, text);
    installed_in(&folder).remove(0)
}

#[tokio::test]
async fn opening_an_extension_shows_its_panel_or_its_connected_devices_controls() {
    let hub = hub_with_devices();
    let mut events = ui_events(&hub);
    let notes = manifest_of(
        "open-panel",
        "notes",
        "wake = \"while-on\"\n[[ui]]\nname = \"main\"\nfile = \"Main.qml\"\nlayer = \"panel\"\n",
    );
    opening::open(&hub, &notes).unwrap();
    let (_, panel) = next_ui_event(&mut events).await;
    assert_eq!(panel, json!({"panel": "ext.notes.main", "args": []}));

    let buds = manifest_of("open-device", "galaxy-buds", BUDS);
    let refused = opening::open(&hub, &buds).unwrap_err();
    assert_eq!(refused.code, "unavailable");
    let own = vec![buds_row(FIRST_BUDS, false), buds_row(SECOND_BUDS, true)];
    hub.set_list(own_devices::TOPIC, among_others(own));
    opening::open(&hub, &buds).unwrap();
    let (_, controls) = next_ui_event(&mut events).await;
    let device = &buds_row(SECOND_BUDS, true)["id"];
    assert_eq!(controls, json!({"panel": "bluetooth", "args": [device]}));

    let bare = manifest_of("open-nothing", "bare", "wake = \"while-on\"\n");
    assert_eq!(opening::open(&hub, &bare).unwrap_err().code, "bad_request");
}
