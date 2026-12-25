use serde_json::Value;
use serde_json::json;

use super::Recorded;
use super::recorded_world;
use crate::modules::display::Backlight;
use crate::modules::osd::actions;
use crate::modules::osd::actions::Focus;
use crate::modules::osd::actions::MonitorLevel;

const MONITOR: &str = "DP-1";
const MONITOR_WITHOUT_DDC: &str = "HDMI-A-1";
const MONITOR_MAX: i64 = 100;
const PANEL: &str = "intel_backlight";
const PANEL_MAX: i64 = 1000;

fn on_monitor(level: i64, after: i64) -> Recorded {
    let mut world = recorded_world(&json!({}));
    world.focus = Focus::Outside(MONITOR.to_string());
    world.monitors.insert(
        MONITOR.to_string(),
        MonitorLevel {
            level,
            max: MONITOR_MAX,
        },
    );
    world.monitor_after = after;
    world
}

fn press(world: &mut Recorded, step: &str) {
    actions::act(&["brightness".to_string(), step.to_string()], world);
}

fn sun(value: f64, before: f64, push: i64) -> Value {
    json!({"kind": "level", "icon": "sun", "value": value, "before": before, "muted": false,
           "push": push, "number": true, "control": "brightness", "screen": MONITOR})
}

fn stepped(step: &str) -> Vec<Value> {
    vec![json!(["display.brightness", {"step": step, "screen": MONITOR}])]
}

#[test]
fn a_key_on_a_monitor_steps_it_and_shows_its_new_level() {
    let mut world = on_monitor(50, 55);
    press(&mut world, "up");
    assert_eq!(world.calls, stepped("up"));
    assert_eq!(world.shown, [sun(0.55, 0.5, 0)]);

    let mut world = on_monitor(50, 40);
    press(&mut world, "-10");
    assert_eq!(world.calls, stepped("-10"));
    assert_eq!(world.shown, [sun(0.4, 0.5, 0)]);
}

#[test]
fn each_press_steps_from_the_monitors_newest_target() {
    let mut world = on_monitor(50, 55);
    press(&mut world, "up");
    world.monitor_after = 60;
    press(&mut world, "up");
    assert_eq!(world.calls.len(), 2);
    assert_eq!(world.shown[1], sun(0.6, 0.55, 0));
}

#[test]
fn a_monitor_at_either_end_pushes_without_a_write() {
    let mut world = on_monitor(MONITOR_MAX, 0);
    press(&mut world, "up");
    assert!(world.calls.is_empty());
    assert_eq!(world.shown, [sun(1.0, 1.0, 1)]);

    let mut world = on_monitor(1, 0);
    press(&mut world, "down");
    assert!(world.calls.is_empty());
    assert_eq!(world.shown, [sun(0.01, 0.01, -1)]);
}

#[test]
fn a_monitor_without_ddc_does_nothing_and_shows_nothing() {
    let mut world = on_monitor(50, 55);
    world.focus = Focus::Outside(MONITOR_WITHOUT_DDC.to_string());
    world.backlight = Some(Backlight {
        name: PANEL.to_string(),
        brightness: 500,
        max_brightness: PANEL_MAX,
    });
    press(&mut world, "up");
    assert!(world.calls.is_empty() && world.shown.is_empty());
}

#[test]
fn a_monitor_refuses_other_steps() {
    let mut world = on_monitor(50, 55);
    press(&mut world, "sideways");
    assert!(world.calls.is_empty() && world.shown.is_empty());
}

#[test]
fn the_panel_keeps_its_own_path_beside_a_monitor() {
    let mut world = on_monitor(50, 55);
    world.focus = Focus::Panel;
    world.backlight = Some(Backlight {
        name: PANEL.to_string(),
        brightness: 500,
        max_brightness: PANEL_MAX,
    });
    world.brightness_after_brightnessctl = 550;
    press(&mut world, "up");
    assert_eq!(
        world.calls,
        [json!([
            "brightnessctl",
            "-q",
            "-d",
            PANEL,
            "--min-value=10",
            "set",
            "+5%"
        ])]
    );
    assert_eq!(
        world.shown,
        [
            json!({"kind": "level", "icon": "sun", "value": 0.55, "before": 0.5,
                "muted": false, "push": 0, "number": true, "control": "brightness"})
        ]
    );
    assert_eq!(world.monitors[MONITOR].level, 50);
}
