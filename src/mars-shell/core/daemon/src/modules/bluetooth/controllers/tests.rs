use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process;

use super::users::User;
use super::{Users, nodes, users_of};

const PAD: &str = "AA:00:00:00:00:50";

struct Computer(PathBuf);

impl Computer {
    fn new(name: &str) -> Computer {
        let root = env::temp_dir().join(format!("mars-controllers-{}-{name}", process::id()));
        fs::create_dir_all(root.join("proc")).unwrap();
        Computer(root)
    }

    fn device(&self, name: &str, driver: &str, address: &str, node: &str) {
        let device = self.0.join("sys/bus/hid/devices").join(name);
        fs::create_dir_all(device.join("hidraw").join(node)).unwrap();
        let about = format!("DRIVER={driver}\nHID_UNIQ={address}\n");
        fs::write(device.join("uevent"), about).unwrap();
    }

    fn runs(&self, pid: &str, name: &str, unit: &str, holding: &Path) {
        let program = self.0.join("proc").join(pid);
        fs::create_dir_all(program.join("fd")).unwrap();
        fs::write(program.join("comm"), format!("{name}\n")).unwrap();
        fs::write(program.join("cgroup"), format!("0::/user.slice/{unit}\n")).unwrap();
        symlink(holding, program.join("fd/5")).unwrap();
    }

    fn node(&self, name: &str) -> PathBuf {
        self.0.join("dev").join(name)
    }

    fn users(&self) -> Users {
        users_of(&self.0.join("proc"), &nodes::of_controllers(&self.0))
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::warn!("removing {}: {error}", self.0.display());
        }
    }
}

#[test]
fn a_controller_is_used_by_whoever_holds_it_but_an_extension_and_a_game_comes_first() {
    let computer = Computer::new("users");
    computer.device(
        "0005:054C:0CE6.0001",
        "playstation",
        "aa:00:00:00:00:50",
        "hidraw4",
    );
    let pad = computer.node("hidraw4");
    computer.runs("10", "run", "mars-ext@playstation.service", &pad);
    computer.runs("11", "steam", "app-steam.scope", &computer.node("null"));
    assert_eq!(computer.users(), Users::new());
    for (pid, name, user) in [
        ("12", "firefox", User::Other),
        ("13", "steam", User::Steam),
        ("14", "winedevice.exe", User::Game),
    ] {
        computer.runs(pid, name, "app.scope", &pad);
        assert_eq!(computer.users(), Users::from([(PAD.to_string(), user)]));
    }
}

#[test]
fn only_controllers_of_the_playstation_driver_with_an_address_are_looked_at() {
    let computer = Computer::new("nodes");
    assert_eq!(nodes::of_controllers(&computer.0), nodes::Nodes::new());
    computer.device(
        "0003:054C:0CE6.0001",
        "playstation",
        "aa:00:00:00:00:50",
        "hidraw4",
    );
    computer.device(
        "0003:046D:C548.0002",
        "hid-generic",
        "aa:00:00:00:00:51",
        "hidraw1",
    );
    computer.device("0003:054C:0CE6.0003", "playstation", "", "hidraw2");
    let expected = nodes::Nodes::from([(PAD.to_string(), computer.node("hidraw4"))]);
    assert_eq!(nodes::of_controllers(&computer.0), expected);
}
