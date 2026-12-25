use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use mars_core_proto::Role;
use mars_core_proto::client::Client;
use mars_core_testkit::steam_app_info;
use mars_core_testkit::steam_app_info::App;
use mars_core_testkit::steam_app_info::Tool;
use serde_json::Value;
use serde_json::json;

use super::Core;
use super::eventually;
use super::game::Desk;
use super::logging_script;
use super::snap;
use super::user_manager::FakeUserManager;

const SOON: Duration = Duration::from_secs(3);
const STEAM_PID: u32 = 900;
const ACCOUNTS: [&str; 2] = ["11", "22"];
pub const LOCAL_CONFIG: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"70\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1528825254\"\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
pub const STEAM_PLAY: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"0\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"proton_9\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"75\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
const OFFERED: [Tool<'static>; 1] = [Tool {
    key: "proton_9",
    app_id: 90,
    name: "Proton 9.0-4",
    runs: "windows",
}];
const MACHINE: &str =
    "case \"$1\" in --machine) echo '{\"chips\": [], \"latest_dlss\": true}' ;; esac\n";

pub struct Gamer {
    pub desk: Desk,
    pub bin: PathBuf,
    pub scripts: PathBuf,
    pub user_manager: FakeUserManager,
    steam: PathBuf,
    proc: PathBuf,
}

pub struct GamesPage(Client);

impl GamesPage {
    #[must_use]
    pub fn opened(core: &Core) -> GamesPage {
        let mut client = core.client(Role::Ctl);
        client.sub(&["gamemode.games"]).unwrap().unwrap();
        eventually(SOON, || {
            snap(&core.socket(), "gamemode.games")["games"].is_array()
        });
        GamesPage(client)
    }

    #[must_use]
    pub fn shows(&self, core: &Core) -> Value {
        assert!(self.0.stream().peer_addr().is_ok());
        snap(&core.socket(), "gamemode.games")
    }
}

impl Gamer {
    #[must_use]
    pub fn new(name: &str) -> Gamer {
        let desk = Desk::new(name);
        let steam = desk.root.join("data/Steam");
        let bin = desk.root.join("bin");
        let proc = desk.root.join("sys/proc");
        let scripts = desk.root.join("prefix/lib/mars/bin");
        for folder in [&bin, &proc, &scripts] {
            fs::create_dir_all(folder).unwrap();
        }
        logging_script(&scripts, "mars-game", MACHINE);
        let gamer = Gamer {
            desk,
            bin,
            scripts,
            user_manager: FakeUserManager::start(),
            steam,
            proc,
        };
        gamer.steam_does("");
        gamer
    }

    pub fn steam_does(&self, more: &str) {
        let comm = self.proc.join(STEAM_PID.to_string()).join("comm");
        let closes = format!(
            "case \"$1\" in -shutdown) echo exited > {} ;; esac\n{more}",
            comm.display()
        );
        logging_script(&self.bin, "steam", &closes);
    }

    pub fn install_steam(&self) {
        for folder in ["steamapps", "config", "appcache"] {
            fs::create_dir_all(self.steam.join(folder)).unwrap();
        }
        let package = "sys/var/lib/pacman/local/steam-1.0-1";
        fs::create_dir_all(self.desk.root.join(package)).unwrap();
        let libraries = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            self.steam.display()
        );
        fs::write(self.steam.join("steamapps/libraryfolders.vdf"), libraries).unwrap();
        for (app_id, name, last_played) in [
            ("70", "Paper Boats", 100),
            ("80", "Harbour", 200),
            ("90", "Proton 9.0", 0),
        ] {
            let manifest = format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app_id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"LastPlayed\"\t\t\"{last_played}\"\n}}\n"
            );
            let file = format!("steamapps/appmanifest_{app_id}.acf");
            fs::write(self.steam.join(file), manifest).unwrap();
        }
        let known = steam_app_info::encoded(&[
            App::new(70, "Game", "").for_systems("windows,linux"),
            App::new(80, "Game", ""),
            App::new(90, "Tool", ""),
            App::new(891_390, "Tool", "").offering(&OFFERED),
        ]);
        fs::write(self.steam.join("appcache/appinfo.vdf"), known).unwrap();
        fs::write(self.steam_play_file(), STEAM_PLAY).unwrap();
        for account in ACCOUNTS {
            let config = self.config_file(account);
            fs::create_dir_all(config.parent().unwrap()).unwrap();
            fs::write(config, LOCAL_CONFIG).unwrap();
        }
    }

    #[must_use]
    pub fn steam_play_file(&self) -> PathBuf {
        self.steam.join("config/config.vdf")
    }

    #[must_use]
    pub fn config_file(&self, account: &str) -> PathBuf {
        self.steam
            .join(format!("userdata/{account}/config/localconfig.vdf"))
    }

    #[must_use]
    pub fn configs(&self) -> Vec<String> {
        ACCOUNTS
            .iter()
            .map(|account| fs::read_to_string(self.config_file(account)).unwrap())
            .collect()
    }

    pub fn run_steam(&self) {
        self.process(STEAM_PID, 1, "steam", "/s/ubuntu12_32/steam -silent");
    }

    pub fn process(&self, pid: u32, parent: u32, program: &str, command_line: &str) {
        let folder = self.proc.join(pid.to_string());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("comm"), format!("{program}\n")).unwrap();
        fs::write(folder.join("cmdline"), command_line.replace(' ', "\0")).unwrap();
        let stat = format!("{pid} ({program}) S {parent} {}", "0 ".repeat(18));
        fs::write(folder.join("stat"), stat).unwrap();
        fs::write(self.proc.join("stat"), "cpu 1\nbtime 1000\n").unwrap();
    }

    #[must_use]
    pub fn process_file(&self, pid: u32, file: &str) -> PathBuf {
        self.proc.join(pid.to_string()).join(file)
    }

    #[must_use]
    pub fn core(&self, extra: &[&str]) -> Core {
        let root = &self.desk.root;
        let [data, sysroot, prefix] =
            ["data", "sys", "prefix"].map(|folder| root.join(folder).display().to_string());
        self.desk.core(
            "hypr,gamemode",
            extra,
            &[
                ("XDG_DATA_HOME", &data),
                ("MARS_SYSROOT", &sysroot),
                ("MARS_PREFIX", &prefix),
                ("PATH", self.bin.to_str().unwrap()),
                ("DBUS_SESSION_BUS_ADDRESS", self.user_manager.address()),
            ],
        )
    }
}

pub fn told(core: &Core, verb: &str, args: Value) -> Result<(), String> {
    core.client(Role::Ui)
        .call(verb, args)
        .unwrap()
        .map(|answer| assert_eq!(answer, json!({})))
        .map_err(|refused| refused.code)
}
