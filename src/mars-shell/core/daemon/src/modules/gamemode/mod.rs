mod choices;
mod compat_tools;
mod covers;
mod focus;
mod games_page;
mod ge_offer;
mod jobs;
mod key_values;
mod launch_options;
mod launcher_script;
mod library;
mod local_config;
mod open_game;
mod picture;
mod playing;
mod process_end;
mod processes;
mod restart;
mod runner;
mod started_with;
mod steam_change;
mod steam_files;
mod steam_play;
mod transactions;

use std::time::Duration;

use mars_core_proto::Kind;
use serde_json::Value;

use crate::module::BoxFuture;
use crate::module::Ctx;
use crate::module::DEFAULT_COMMAND_TIMEOUT;
use crate::module::Module;

pub struct GameMode;

impl Module for GameMode {
    fn id(&self) -> &'static str {
        "gamemode"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![
            (runner::TOPIC.into(), Kind::State),
            (games_page::TOPIC.into(), Kind::State),
        ]
    }

    fn timeout(&self, verb: &str) -> Option<Duration> {
        Some(match verb {
            "gamemode.change_steam" => steam_change::TIMEOUT,
            "gamemode.restart_game" => restart::TIMEOUT,
            _ => DEFAULT_COMMAND_TIMEOUT,
        })
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move { runner::run(ctx).await })
    }
}
