use std::path::Path;

use serde_json::json;
use tokio::time;

use super::*;
use crate::sample::Sample;
use crate::sample::tests::resting;
use crate::settings::TurnOff;

const HALF_MINUTE: Duration = Duration::from_secs(30);
const ADDRESS: &str = "AA:00:00:00:00:50";

fn used_by(pad: &mut DualSense, user: Option<&str>) {
    let users = user.map_or(json!({}), |user| json!({ADDRESS: user}));
    pad.told(USERS, &json!({"users": users}));
}

fn heard_of(bus: Bus, file: &Path, saved: Option<Settings>, user: Option<&str>) -> DualSense {
    let mut pad = DualSense::of_product("sony-dualsense-wireless-controller-ps5");
    used_by(&mut pad, user);
    pad.received(&Heard::Present {
        bus,
        address: ADDRESS.to_string(),
        file: file.to_path_buf(),
        saved,
    });
    pad
}

fn asked(pad: &mut DualSense) -> Vec<Request> {
    let asked = pad.to_ask();
    for request in &asked {
        pad.sent(*request);
    }
    asked
}

async fn wait_for(pad: &mut DualSense, wait: Duration) -> Vec<Request> {
    time::advance(wait).await;
    let now = Instant::now();
    if pad.wake_at().is_some_and(|at| at <= now) {
        pad.woke(now);
    }
    asked(pad)
}

fn nowhere() -> &'static Path {
    Path::new("/nonexistent/controller.json")
}

fn rested() -> Heard {
    Heard::Felt(Sample::read(Bus::Bluetooth, &resting()))
}

fn never_off() -> Settings {
    Settings {
        turn_off: TurnOff::Never,
        ..Settings::default()
    }
}

#[tokio::test(start_paused = true)]
async fn a_controller_nobody_has_set_is_left_as_it_is() {
    let mut pad = heard_of(Bus::Usb, nowhere(), None, None);
    assert_eq!(pad.link(), Link::Ready);
    assert_eq!(pad.wake_at(), None);
    assert_eq!(wait_for(&mut pad, HALF_MINUTE).await, []);
    used_by(&mut pad, Some("steam"));
    used_by(&mut pad, None);
    assert_eq!(asked(&mut pad), []);
}

#[tokio::test(start_paused = true)]
async fn saved_settings_are_put_back_once_the_controller_has_settled() {
    let saved = never_off();
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), Some(saved), None);
    assert_eq!(asked(&mut pad), []);
    let put_back = [Request::PutBack(saved, None)];
    assert_eq!(wait_for(&mut pad, SETTLES_FOR).await, put_back);
    assert_eq!(pad.wake_at(), None);
    assert_eq!(asked(&mut pad), []);
}

#[tokio::test(start_paused = true)]
async fn another_app_has_the_controller_to_itself_and_the_settings_return_after_it() {
    let saved = never_off();
    let steam = Some("steam");
    let mut pad = heard_of(Bus::Usb, nowhere(), Some(saved), steam);
    assert_eq!(wait_for(&mut pad, SETTLES_FOR).await, []);
    assert_eq!(pad.view()["used_by"], "Steam");
    let refused = pad.set_request(Control::Vibration, &json!(2));
    assert!(matches!(refused, Err(Refused::NotWhile(_))));
    used_by(&mut pad, None);
    assert_eq!(asked(&mut pad), [Request::PutBack(saved, None)]);
    assert_eq!(pad.view()["used_by"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn a_change_is_kept_on_disk_and_shown() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("pad.json");
    let mut pad = heard_of(Bus::Usb, &file, None, None);
    let changes = [
        (Control::Colour, json!("red")),
        (Control::Brightness, json!(5)),
        (Control::Player, json!("3")),
        (Control::PlayerBrightness, json!("low")),
        (Control::Vibration, json!(0)),
        (Control::TurnOff, json!("never")),
    ];
    for (control, value) in changes {
        let request = pad.set_request(control, &value).unwrap();
        assert!(!DualSense::never_sent(&DualSense::framed(request).unwrap()));
        pad.sent(request);
        let shown = &pad.view()[control.word()];
        let held = shown.get("chosen").or(shown.get("value"));
        assert_eq!(held, Some(&value));
        assert_eq!(DualSense::control(control.word()), Some(control));
    }
    assert_eq!(saved::read(&file), Some(pad.settings));
}

#[tokio::test(start_paused = true)]
async fn a_new_vibration_strength_is_felt_once_and_nothing_else_is() {
    let folder = tempfile::tempdir().unwrap();
    let mut pad = heard_of(Bus::Usb, &folder.path().join("pad.json"), None, None);
    let changes = [
        (Control::Vibration, json!(3), true),
        (Control::Vibration, json!(3), false),
        (Control::Colour, json!("red"), false),
        (Control::Vibration, json!(0), true),
    ];
    for (control, value, felt) in changes {
        let request = pad.set_request(control, &value).unwrap();
        pad.sent(request);
        let rolls = if felt { vec![Request::Roll] } else { vec![] };
        assert_eq!(asked(&mut pad), rolls, "{control:?} {value}");
        assert_eq!(asked(&mut pad), []);
    }
}

#[tokio::test(start_paused = true)]
async fn a_value_out_of_range_is_refused() {
    let pad = heard_of(Bus::Usb, nowhere(), None, None);
    let odd = [
        (Control::Colour, json!("pink")),
        (Control::Brightness, json!(21)),
        (Control::Vibration, json!(8)),
        (Control::Vibration, json!(-1)),
        (Control::Player, json!(3)),
        (Control::TurnOff, Value::Null),
    ];
    for (control, value) in odd {
        let refused = pad.set_request(control, &value);
        assert!(matches!(refused, Err(Refused::BadValue { .. })), "{value}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_theme_colour_follows_the_desktop_and_other_colours_do_not() {
    let theme = |accent: &str| json!({"colors": {"accent": accent}});
    let follows = Settings {
        colour: Colour::Theme,
        ..never_off()
    };
    for (saved, writes) in [(follows, 1), (never_off(), 0)] {
        let mut pad = heard_of(Bus::Usb, nowhere(), Some(saved), None);
        wait_for(&mut pad, SETTLES_FOR).await;
        pad.told("theme", &theme("#FF8A4C"));
        assert_eq!(asked(&mut pad).len(), writes);
        pad.told("theme", &theme("#ff8a4c"));
        pad.told("theme", &Value::Null);
        pad.told("bluetooth", &theme("#000000"));
        assert_eq!(asked(&mut pad), []);
    }
}

#[tokio::test(start_paused = true)]
async fn a_rainbow_moves_only_while_it_is_chosen_lit_and_nobody_else_has_the_controller() {
    let cycling = Settings {
        colour: Colour::Rainbow,
        ..never_off()
    };
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), Some(cycling), None);
    wait_for(&mut pad, SETTLES_FOR).await;
    let shown = pad.view();
    for _ in 0..5 {
        let moved = wait_for(&mut pad, rainbow::STEP).await;
        assert!(matches!(moved[..], [Request::PutBack(_, Some(_))]));
    }
    assert_eq!(pad.view(), shown);
    used_by(&mut pad, Some("steam"));
    assert_eq!(pad.wake_at(), None);
    used_by(&mut pad, None);
    assert_eq!(asked(&mut pad).len(), 1);
    assert!(pad.wake_at().is_some());
    let dark = Settings {
        brightness: 0,
        ..cycling
    };
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), Some(dark), None);
    wait_for(&mut pad, SETTLES_FOR).await;
    assert_eq!(pad.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_rainbow_picked_long_after_connecting_asks_for_a_moment_still_to_come() {
    let folder = tempfile::tempdir().unwrap();
    let mut pad = heard_of(Bus::Usb, &folder.path().join("pad.json"), None, None);
    time::advance(HALF_MINUTE).await;
    let request = pad.set_request(Control::Colour, &json!("rainbow")).unwrap();
    pad.sent(request);
    for _ in 0..3 {
        assert_eq!(pad.wake_at(), Some(Instant::now() + rainbow::STEP));
        assert_eq!(wait_for(&mut pad, rainbow::STEP).await.len(), 1);
    }
    time::advance(rainbow::STEP).await;
    pad.woke(Instant::now());
    pad.ask_no_more();
    assert_eq!(pad.wake_at(), Some(Instant::now() + rainbow::STEP));
}

async fn felt_for(pad: &mut DualSense, half_minutes: u32, feeling: &Heard) -> bool {
    for _ in 0..half_minutes {
        assert_eq!(wait_for(pad, HALF_MINUTE).await, [Request::Feel]);
        pad.received(feeling);
        if asked(pad) == [Request::TurnOff] {
            return true;
        }
    }
    false
}

#[tokio::test(start_paused = true)]
async fn a_controller_left_alone_is_turned_off_after_the_minutes_chosen() {
    let saved = Settings {
        turn_off: TurnOff::Minutes5,
        ..Settings::default()
    };
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), Some(saved), None);
    wait_for(&mut pad, SETTLES_FOR).await;
    time::advance(HALF_MINUTE.checked_sub(SETTLES_FOR).unwrap()).await;
    pad.woke(Instant::now());
    assert_eq!(asked(&mut pad), [Request::Feel]);
    pad.received(&rested());
    assert!(!felt_for(&mut pad, 9, &rested()).await);
    assert!(felt_for(&mut pad, 1, &rested()).await);
}

#[tokio::test(start_paused = true)]
async fn a_controller_in_use_or_unreadable_or_on_the_cable_stays_on() {
    let mut pressed = resting();
    pressed[9] = 0x28;
    let used = Heard::Felt(Sample::read(Bus::Bluetooth, &pressed));
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), None, None);
    assert!(!felt_for(&mut pad, 100, &used).await);
    assert!(!felt_for(&mut pad, 100, &Heard::Felt(None)).await);
    let wired = heard_of(Bus::Usb, nowhere(), None, None);
    assert_eq!(wired.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_ends_forgets_the_controller_and_takes_no_change() {
    let mut pad = heard_of(Bus::Bluetooth, nowhere(), None, None);
    pad.link_lost(Instant::now());
    assert_eq!(pad.wake_at(), None);
    assert_eq!(pad.to_ask(), []);
    let refused = pad.set_request(Control::Vibration, &json!(2));
    assert_eq!(refused, Err(Refused::NotReady));
}
