#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;

use common::calls;
use common::die_with_parent;
use common::eventually;
use common::game::a_game;
use common::game::another_window;
use common::gamer::Gamer;
use common::gamer::GamesPage;
use common::gamer::told;
use common::snap;
use serde_json::Value;
use serde_json::json;

const SOON: Duration = Duration::from_secs(3);
const STEAM: u32 = 900;
const STARTED_AGAIN: u32 = 1;
const STARTED: u64 = 0;

struct Launched {
    reaper: Child,
    game: u32,
}

impl Launched {
    fn in_steam(gamer: &Gamer, app_id: &str) -> Launched {
        let mut command = Command::new("sh");
        command
            .args(["-c", "sleep 60 & echo $!; wait"])
            .stdout(Stdio::piped());
        die_with_parent(&mut command);
        let mut reaper = command.spawn().unwrap();
        let mut said = String::new();
        BufReader::new(reaper.stdout.take().unwrap())
            .read_line(&mut said)
            .unwrap();
        let game = said.trim().parse().unwrap();
        let command_line = format!("/s/reaper SteamLaunch AppId={app_id} -- /s/boats");
        gamer.process(reaper.id(), STEAM, "reaper", &command_line);
        gamer.process(game, reaper.id(), "boats", "/s/boats");
        Launched { reaper, game }
    }

    fn pid(&self) -> u32 {
        self.reaper.id()
    }
}

impl Drop for Launched {
    fn drop(&mut self) {
        Command::new("kill")
            .arg(self.game.to_string())
            .stderr(Stdio::null())
            .status()
            .ok();
        self.reaper.wait().ok();
    }
}

fn record(gamer: &Gamer, launched: &Launched, started: u64) {
    let records = gamer.desk.root.join("run/mars/games");
    fs::create_dir_all(&records).unwrap();
    let record = json!({
        "pid": launched.pid(),
        "started": started,
        "live": true,
        "picture": {"upscale": "off", "latest_dlss": false, "frame_limit": 60, "overlay": "off",
                    "graphics_chip": "dedicated"},
    });
    fs::write(records.join("70.json"), record.to_string()).unwrap();
}

fn refreshes(gamer: &Gamer) -> usize {
    let refresh = "mars-game --refresh 70";
    calls(&gamer.scripts)
        .iter()
        .filter(|call| *call == refresh)
        .count()
}

#[test]
fn an_open_game_is_named_until_it_ends_whatever_has_the_focus() {
    let gamer = Gamer::new("open");
    gamer.install_steam();
    let launched = Launched::in_steam(&gamer, "70");
    let core = gamer.core(&[]);
    let state = || snap(&core.socket(), "gamemode");
    assert_eq!(
        state()["playing"],
        json!({"id": "70", "name": "Paper Boats", "since": 1000, "pid": launched.pid()})
    );
    assert_eq!(state()["on"], false);

    for pid in [launched.pid(), launched.game] {
        fs::remove_file(gamer.process_file(pid, "cmdline")).unwrap();
    }
    drop(launched);
    eventually(SOON, || state()["playing"] == Value::Null);
}

#[test]
fn a_games_window_brings_its_record_and_stays_the_way_back_to_it() {
    let gamer = Gamer::new("way-back");
    gamer.install_steam();
    let launched = Launched::in_steam(&gamer, "70");
    let core = gamer.core(&[]);
    let page = GamesPage::opened(&core);
    let has_window = || page.shows(&core)["playing"]["window"] == json!(true);
    assert!(!has_window());
    let same = json!({"game": "70", "frame_limit": 60});
    assert_eq!(told(&core, "gamemode.set", same), Ok(()));
    assert_eq!(page.shows(&core)["playing"]["live"], json!(false));
    assert_eq!(page.shows(&core)["playing"]["waits"], json!([]));

    record(&gamer, &launched, STARTED);
    gamer.desk.focus(a_game("Paper Boats"));
    eventually(SOON, has_window);
    assert_eq!(page.shows(&core)["playing"]["live"], json!(true));
    gamer.desk.focus(another_window());
    eventually(SOON, || {
        snap(&core.socket(), "gamemode")["on"] == json!(false)
    });
    assert!(has_window());
}

#[test]
fn a_change_reaches_the_open_game_or_waits_for_a_restart() {
    let gamer = Gamer::new("changed");
    gamer.install_steam();
    let launched = Launched::in_steam(&gamer, "70");
    record(&gamer, &launched, STARTED);
    let core = gamer.core(&[]);
    let page = GamesPage::opened(&core);
    let same = json!({"frame_limit": 60});
    assert_eq!(told(&core, "gamemode.set", same), Ok(()));
    assert_eq!(page.shows(&core)["playing"]["waits"], json!([]));

    let own = json!({"game": "70", "frame_limit": 30, "upscale": "quality"});
    assert_eq!(told(&core, "gamemode.set", own), Ok(()));
    let shown = page.shows(&core);
    assert_eq!(shown["playing"]["waits"], json!(["upscale"]));
    assert_eq!(
        shown["games"][1]["own"],
        json!({"frame_limit": 30, "upscale": "quality"})
    );
    assert_eq!(refreshes(&gamer), 3);

    let reset = told(&core, "gamemode.reset", json!({"game": "70"}));
    assert_eq!(reset, Ok(()));
    let shown = page.shows(&core);
    assert_eq!(shown["playing"]["waits"], json!([]));
    assert_eq!(shown["games"][1]["own"], Value::Null);
    assert!(
        !gamer.desk.settings().contains("70"),
        "{}",
        gamer.desk.settings()
    );
}

#[test]
fn a_change_made_while_the_game_starts_reaches_it_once_it_is_known() {
    let gamer = Gamer::new("starting");
    gamer.install_steam();
    let launched = Launched::in_steam(&gamer, "70");
    let core = gamer.core(&[]);
    let own = json!({"game": "70", "frame_limit": 30});
    assert_eq!(told(&core, "gamemode.set", own), Ok(()));
    assert_eq!(refreshes(&gamer), 0);

    record(&gamer, &launched, STARTED);
    gamer.desk.focus(a_game("Paper Boats"));
    eventually(SOON, || refreshes(&gamer) == 1);
}

#[test]
fn a_record_of_an_earlier_process_is_not_believed() {
    let gamer = Gamer::new("stale");
    gamer.install_steam();
    let launched = Launched::in_steam(&gamer, "70");
    record(&gamer, &launched, STARTED + 1);
    let core = gamer.core(&[]);
    let playing = GamesPage::opened(&core).shows(&core)["playing"].clone();
    assert_eq!(playing["live"], json!(false));
    assert_eq!(playing["waits"], json!([]));
}

#[test]
fn restarting_ends_the_game_and_asks_steam_for_it_again() {
    let gamer = Gamer::new("restarted");
    gamer.install_steam();
    let mut launched = Launched::in_steam(&gamer, "70");
    gamer.process(STARTED_AGAIN, STEAM, "reaper", "nothing yet");
    gamer.steam_does(&format!(
        "printf '/s/reaper\\0SteamLaunch\\0AppId=70\\0' > {}\n",
        gamer.process_file(STARTED_AGAIN, "cmdline").display()
    ));
    let core = gamer.core(&[]);

    for (asked, refused) in [
        (json!({}), "bad_request"),
        (json!({"pid": STEAM}), "not_found"),
    ] {
        let answer = told(&core, "gamemode.restart_game", asked);
        assert_eq!(answer, Err(refused.into()));
    }
    assert!(launched.reaper.try_wait().unwrap().is_none());
    let this_one = json!({"pid": launched.pid()});
    assert_eq!(told(&core, "gamemode.restart_game", this_one), Ok(()));
    assert!(launched.reaper.try_wait().unwrap().is_some());
    assert_eq!(calls(&gamer.bin), ["steam steam://rungameid/70"]);
}

#[test]
fn with_no_game_open_there_is_nothing_to_restart_or_go_back_to() {
    let gamer = Gamer::new("nothing-open");
    gamer.install_steam();
    let core = gamer.core(&[]);
    for verb in ["gamemode.restart_game", "gamemode.back_to_game"] {
        assert_eq!(
            told(&core, verb, json!({"pid": STEAM})),
            Err("not_found".into()),
            "{verb}"
        );
    }
}
