#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::env;
use std::fs;
use std::fs::OpenOptions;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

use common::demo::Follow;
use common::{Core, remove_dir_if_present, snap};
use mars_core_proto::Role;
use serde_json::json;

const TOPIC: &str = "bluetooth-controllers";
const PAD: &str = "AA:00:00:00:00:50";
const SOON: u64 = 10;

struct Computer(PathBuf);

impl Computer {
    fn with_a_controller() -> Computer {
        let root = env::temp_dir().join(format!("mars-controllers-core-{}", process::id()));
        remove_dir_if_present(&root);
        let device = root.join("sys/bus/hid/devices/0003:054C:0CE6.0001");
        fs::create_dir_all(device.join("hidraw/hidraw4")).unwrap();
        fs::write(
            device.join("uevent"),
            format!("DRIVER=playstation\nHID_UNIQ={}\n", PAD.to_lowercase()),
        )
        .unwrap();
        fs::create_dir_all(root.join("dev")).unwrap();
        fs::write(root.join("dev/hidraw4"), "").unwrap();
        let steam = root.join("proc/42");
        fs::create_dir_all(steam.join("fd")).unwrap();
        fs::write(steam.join("comm"), "steam\n").unwrap();
        Computer(root)
    }

    fn steam_opens_it(&self) {
        let node = self.0.join("dev/hidraw4");
        symlink(&node, self.0.join("proc/42/fd/7")).unwrap();
        OpenOptions::new().read(true).open(node).unwrap();
    }

    fn steam_closes_it(&self) {
        fs::remove_file(self.0.join("proc/42/fd/7")).unwrap();
        OpenOptions::new()
            .read(true)
            .open(self.0.join("dev/hidraw4"))
            .unwrap();
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        remove_dir_if_present(&self.0);
    }
}

#[test]
fn a_follower_hears_steam_take_the_controller_and_let_it_go() {
    let computer = Computer::with_a_controller();
    let root = computer.0.to_str().unwrap();
    let core = Core::start_with(&["--modules", TOPIC], &[("MARS_SYSROOT", root)]);
    let nobody = json!({});
    let users_are =
        |follow: &Follow, users: &serde_json::Value| follow.get(TOPIC)["users"] == *users;
    let mut follow = Follow::new(&core, Role::Ctl, &[TOPIC]);
    follow.until(SOON, "nobody uses it", |follow| users_are(follow, &nobody));
    std::thread::sleep(Duration::from_millis(300));
    computer.steam_opens_it();
    let steam = json!({PAD: "steam"});
    follow.until(SOON, "Steam uses it", |follow| users_are(follow, &steam));
    computer.steam_closes_it();
    follow.until(SOON, "Steam let it go", |follow| users_are(follow, &nobody));
    computer.steam_opens_it();
    follow.until(SOON, "Steam uses it again", |follow| {
        users_are(follow, &steam)
    });
    drop(follow);
    common::eventually(Duration::from_secs(SOON), || {
        snap(&core.socket(), TOPIC)["users"] == nobody
    });
}
