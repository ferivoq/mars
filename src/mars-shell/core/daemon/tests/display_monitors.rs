#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use common::Core;
use common::eventually;
use common::screens::Screens;
use common::screens::fixture;
use common::screens::wait_for_things;
use common::snap;
use mars_core_proto::Role;
use mars_core_proto::client::Client;
use serde_json::Value;
use serde_json::json;

const FOUND_WITHIN: Duration = Duration::from_secs(10);
const WRITTEN_WITHIN: Duration = Duration::from_secs(3);
const PAST_THE_TIMEOUT: Duration = Duration::from_secs(6);
const PAST_THE_SETTLING: Duration = Duration::from_secs(4);
const ANSWERS_WITHIN: Duration = Duration::from_millis(500);
const FEW_WRITES: usize = 10;
const DP: &str = "14";
const HDMI: &str = "15";

fn ddcutil_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ddcutil")
        .join(name)
}

fn bin_of(screens: &Screens) -> PathBuf {
    let bin = screens.root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    common::logging_script(&bin, "brightnessctl", "");
    bin
}

fn fake_ddcutil(bin: &Path) {
    let body = format!(
        "for word in \"$@\"; do bus=$word; done\n\
         case \"$1\" in\n\
         detect) cat {detect} ;;\n\
         getvcp) cat {reading} ;;\n\
         setvcp) [ -e {bin}/hang-$bus ] && exec sleep 30\n\
         [ -e {bin}/fail ] && exit 1\n\
         sleep 0.2 ;;\n\
         esac\n",
        detect = ddcutil_fixture("detect.txt").display(),
        reading = ddcutil_fixture("getvcp.txt").display(),
        bin = bin.display(),
    );
    common::logging_script(bin, "ddcutil", &body);
}

fn core_of(screens: &Screens, bin: &Path) -> Core {
    let path = format!("{}:/usr/bin", bin.display());
    screens.core("arrangement,display", &[], &[("PATH", path.as_str())])
}

fn monitors(core: &Core) -> Value {
    snap(&core.socket(), "display")["monitors"].clone()
}

fn found(core: &Core, connectors: &[&str]) {
    eventually(FOUND_WITHIN, || {
        let shown = monitors(core);
        connectors
            .iter()
            .all(|connector| shown.get(connector).is_some())
    });
}

fn writes(bin: &Path, bus: &str) -> Vec<String> {
    let on_bus = format!("--bus {bus}");
    common::calls(bin)
        .into_iter()
        .filter(|call| call.starts_with("ddcutil setvcp") && call.ends_with(&on_bus))
        .collect()
}

fn write_of(level: i64, bus: &str) -> String {
    format!("ddcutil setvcp 10 {level} --noverify --bus {bus}")
}

fn set(ui: &mut Client, screen: &str, share: f64) {
    ui.call(
        "display.brightness",
        json!({"set": share, "screen": screen}),
    )
    .unwrap()
    .unwrap();
}

fn refused(ui: &mut Client, args: Value) -> String {
    ui.call("display.brightness", args)
        .unwrap()
        .unwrap_err()
        .code
}

fn three_screens() -> Value {
    let mut monitors = fixture("desk.json");
    let mut second = monitors[1].clone();
    second["id"] = json!(2);
    second["name"] = json!("HDMI-A-1");
    second["serial"] = json!("8YR5678");
    second["description"] = json!("Dell Inc. DELL U2723QE 8YR5678");
    second["x"] = json!(4360);
    monitors.as_array_mut().unwrap().push(second);
    monitors
}

fn add_panel(screens: &Screens) {
    let panel = screens.root.join("sys/sys/class/backlight/intel_backlight");
    fs::create_dir_all(&panel).unwrap();
    for (file, text) in [
        ("brightness", "12\n"),
        ("max_brightness", "400\n"),
        ("actual_brightness", "12\n"),
    ] {
        fs::write(panel.join(file), text).unwrap();
    }
}

#[test]
fn quick_sets_end_on_the_last_and_a_step_starts_from_it() {
    let screens = Screens::new("ddc-quick", "desk.json");
    let bin = bin_of(&screens);
    fake_ddcutil(&bin);
    let core = core_of(&screens, &bin);
    found(&core, &["DP-1"]);
    assert_eq!(monitors(&core), json!({"DP-1": {"level": 0.5, "max": 100}}));
    let mut ui = core.client(Role::Ui);
    for percent in 24..=73_u8 {
        set(&mut ui, "DP-1", f64::from(percent) / 100.0);
    }
    assert_eq!(monitors(&core)["DP-1"]["level"], json!(0.73));
    eventually(WRITTEN_WITHIN, || {
        writes(&bin, DP).last() == Some(&write_of(73, DP))
    });
    assert!(
        writes(&bin, DP).len() <= FEW_WRITES,
        "{:?}",
        writes(&bin, DP)
    );
    ui.call(
        "display.brightness",
        json!({"step": "up", "screen": "DP-1"}),
    )
    .unwrap()
    .unwrap();
    assert_eq!(monitors(&core)["DP-1"]["level"], json!(0.78));
    eventually(WRITTEN_WITHIN, || {
        writes(&bin, DP).last() == Some(&write_of(78, DP))
    });
    assert_eq!(
        refused(&mut ui, json!({"set": 0.5, "screen": "HDMI-A-1"})),
        "unavailable"
    );
    assert_eq!(
        refused(&mut ui, json!({"step": "x", "screen": "DP-1"})),
        "bad_request"
    );
    let detects = common::calls(&bin)
        .iter()
        .filter(|call| call.starts_with("ddcutil detect"))
        .count();
    assert_eq!(detects, 1, "one look, no polling");
}

#[test]
fn a_failed_write_goes_back_and_three_in_a_row_drop_the_monitor() {
    let screens = Screens::new("ddc-fail", "desk.json");
    let bin = bin_of(&screens);
    fake_ddcutil(&bin);
    let core = core_of(&screens, &bin);
    found(&core, &["DP-1"]);
    let mut ui = core.client(Role::Ui);
    fs::write(bin.join("fail"), "").unwrap();
    for attempt in 1..=2 {
        set(&mut ui, "DP-1", 0.9);
        eventually(WRITTEN_WITHIN, || writes(&bin, DP).len() == attempt);
        eventually(WRITTEN_WITHIN, || {
            monitors(&core)["DP-1"]["level"] == json!(0.5)
        });
    }
    set(&mut ui, "DP-1", 0.9);
    eventually(WRITTEN_WITHIN, || monitors(&core).is_null());
    assert_eq!(
        refused(&mut ui, json!({"set": 0.5, "screen": "DP-1"})),
        "unavailable"
    );
    fs::remove_file(bin.join("fail")).unwrap();
    ui.call("display.monitors_read", json!({}))
        .unwrap()
        .unwrap();
    found(&core, &["DP-1"]);
    assert_eq!(monitors(&core), json!({"DP-1": {"level": 0.5, "max": 100}}));
}

#[test]
fn a_hung_monitor_holds_back_neither_another_nor_the_panel() {
    let screens = Screens::new("ddc-hung", "desk.json");
    add_panel(&screens);
    let bin = bin_of(&screens);
    fake_ddcutil(&bin);
    let core = core_of(&screens, &bin);
    wait_for_things(&core, 2);
    screens.connect_these(three_screens());
    found(&core, &["DP-1", "HDMI-A-1"]);
    let mut ui = core.client(Role::Ui);
    fs::write(bin.join(format!("hang-{DP}")), "").unwrap();
    set(&mut ui, "DP-1", 0.2);
    set(&mut ui, "HDMI-A-1", 0.3);
    eventually(WRITTEN_WITHIN, || {
        writes(&bin, HDMI) == [write_of(30, HDMI)]
    });
    let asked = Instant::now();
    ui.call("display.brightness", json!({"set": 0.5}))
        .unwrap()
        .unwrap();
    let night_light = ui.call("display.nightlight", json!({"on": true})).unwrap();
    assert!(asked.elapsed() < ANSWERS_WITHIN, "{:?}", asked.elapsed());
    assert_eq!(night_light.unwrap_err().code, "unavailable");
    assert!(
        common::calls(&bin).contains(&"brightnessctl -q -d intel_backlight set 200".to_owned())
    );
    assert_eq!(writes(&bin, DP), [write_of(20, DP)]);
    assert_eq!(monitors(&core)["DP-1"]["level"], json!(0.2));
    eventually(PAST_THE_TIMEOUT, || {
        monitors(&core)["DP-1"]["level"] == json!(0.5)
    });
    assert_eq!(monitors(&core)["HDMI-A-1"]["level"], json!(0.3));
}

#[test]
fn unplugging_mid_write_drops_the_monitor() {
    let screens = Screens::new("ddc-unplug", "desk.json");
    let bin = bin_of(&screens);
    fake_ddcutil(&bin);
    let core = core_of(&screens, &bin);
    found(&core, &["DP-1"]);
    let mut ui = core.client(Role::Ui);
    fs::write(bin.join(format!("hang-{DP}")), "").unwrap();
    set(&mut ui, "DP-1", 0.2);
    eventually(WRITTEN_WITHIN, || writes(&bin, DP).len() == 1);
    screens.connect("laptop.json");
    eventually(FOUND_WITHIN, || monitors(&core).is_null());
    assert_eq!(
        refused(&mut ui, json!({"set": 0.5, "screen": "DP-1"})),
        "unavailable"
    );
}

#[test]
fn without_ddcutil_there_are_no_monitors() {
    let screens = Screens::new("ddc-missing", "desk.json");
    let bin = bin_of(&screens);
    let path = bin.to_str().unwrap();
    let core = screens.core("arrangement,display", &[], &[("PATH", path)]);
    wait_for_things(&core, 2);
    thread::sleep(PAST_THE_SETTLING);
    assert!(snap(&core.socket(), "display").get("monitors").is_none());
    let mut ui = core.client(Role::Ui);
    assert_eq!(
        refused(&mut ui, json!({"set": 0.5, "screen": "DP-1"})),
        "unavailable"
    );
    assert_eq!(common::calls(&bin), Vec::<String>::new());
}
