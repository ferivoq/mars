#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::thread;
use std::time::Duration;

use common::Bus;
use common::BusKind;
use common::Core;
use common::eventually;
use common::screens::SOON;
use common::screens::Screens;
use common::screens::fixture;
use common::screens::wait_for_things;
use common::snap;
use serde_json::json;
use tokio::runtime::Runtime;
use zbus::Connection;

const LOGIND: &str = "org.freedesktop.login1";
const QUIET_FOR: Duration = Duration::from_millis(1500);
const ONE_MORE_TRY: Duration = Duration::from_millis(2500);

struct Laptop {
    core: Core,
    screens: Screens,
    logind: Connection,
    runtime: Runtime,
    _system_bus: Bus,
}

impl Laptop {
    fn new(case: &str, extra: &[&str]) -> Laptop {
        let screens = Screens::new(case, "laptop.json");
        let system_bus = Bus::start(BusKind::System);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let logind = zbus::connection::Builder::address(system_bus.address.as_str())
            .unwrap()
            .name(LOGIND)
            .unwrap()
            .build();
        let logind = runtime.block_on(logind).unwrap();
        let core = screens.core(
            "arrangement,session",
            extra,
            &[("DBUS_SYSTEM_BUS_ADDRESS", system_bus.address.as_str())],
        );
        wait_for_things(&core, 1);
        let laptop = Laptop {
            core,
            screens,
            logind,
            runtime,
            _system_bus: system_bus,
        };
        eventually(SOON, || {
            laptop.prepares_for_sleep(true);
            laptop.asleep()
        });
        laptop
    }

    fn asleep(&self) -> bool {
        snap(&self.core.socket(), "session")["sleeping"] == true
    }

    fn prepares_for_sleep(&self, going_to_sleep: bool) {
        let body = (going_to_sleep,);
        let told = self.logind.emit_signal(
            None::<&str>,
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            "PrepareForSleep",
            &body,
        );
        self.runtime.block_on(told).unwrap();
    }

    fn wakes(&self) {
        self.prepares_for_sleep(false);
        eventually(SOON, || !self.asleep());
    }

    fn falls_asleep(&self) {
        self.prepares_for_sleep(true);
        eventually(SOON, || self.asleep());
    }
}

#[test]
fn a_wake_lights_and_redraws_the_screens_once() {
    let laptop = Laptop::new("wake", &[]);
    assert_eq!(laptop.screens.wakes(), 0);
    laptop.wakes();
    eventually(SOON, || laptop.screens.wakes() == 1);
    thread::sleep(QUIET_FOR);
    assert_eq!(laptop.screens.wakes(), 1);
}

#[test]
fn a_wake_under_a_shut_lid_stays_dark_until_it_opens() {
    let laptop = Laptop::new("wake-shut", &[]);
    laptop.screens.set_lid("closed");
    laptop.wakes();
    thread::sleep(QUIET_FOR);
    assert_eq!(laptop.screens.wakes(), 0);
    laptop.screens.lid_moved(&laptop.core, "open");
    eventually(SOON, || laptop.screens.wakes() == 1);
}

#[test]
fn a_wake_under_a_shut_lid_lights_another_screen() {
    let laptop = Laptop::new("wake-desk", &[]);
    laptop.screens.set_lid("closed");
    let mut desk = fixture("desk.json");
    desk[1]["x"] = json!(4000);
    laptop.screens.connect_these(desk);
    wait_for_things(&laptop.core, 2);
    laptop.wakes();
    eventually(SOON, || laptop.screens.wakes() == 1);
}

#[test]
fn a_refused_wake_is_tried_again_until_it_works() {
    let laptop = Laptop::new("wake-refused", &[]);
    laptop.screens.refuse_wakes(true);
    laptop.wakes();
    eventually(SOON, || laptop.screens.wakes() == 2);
    laptop.screens.refuse_wakes(false);
    eventually(SOON, || laptop.screens.wakes() == 3);
    thread::sleep(ONE_MORE_TRY);
    assert_eq!(laptop.screens.wakes(), 3);
}

#[test]
fn falling_asleep_again_ends_the_tries() {
    let laptop = Laptop::new("wake-asleep", &[]);
    laptop.screens.refuse_wakes(true);
    laptop.wakes();
    eventually(SOON, || laptop.screens.wakes() >= 1);
    laptop.falls_asleep();
    thread::sleep(QUIET_FOR);
    let asked = laptop.screens.wakes();
    thread::sleep(ONE_MORE_TRY);
    assert_eq!(laptop.screens.wakes(), asked);
}

#[test]
fn shutting_the_lid_ends_the_tries() {
    let laptop = Laptop::new("wake-lid", &[]);
    laptop.screens.refuse_wakes(true);
    laptop.wakes();
    eventually(SOON, || laptop.screens.wakes() >= 1);
    laptop.screens.lid_moved(&laptop.core, "closed");
    thread::sleep(QUIET_FOR);
    let asked = laptop.screens.wakes();
    thread::sleep(ONE_MORE_TRY);
    assert_eq!(laptop.screens.wakes(), asked);
}

#[test]
fn an_observing_core_leaves_the_wake_to_the_live_one() {
    let laptop = Laptop::new("wake-observe", &["--observe"]);
    laptop.wakes();
    thread::sleep(QUIET_FOR);
    assert_eq!(laptop.screens.wakes(), 0);
}
