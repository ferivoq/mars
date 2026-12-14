mod aur;
mod cached_icons;
mod catalog_file;
mod drivers_file;
mod image_queue;
mod images;
mod installed;
mod job;
mod live;
mod pacman;
mod pages;
mod part_of_mars;
mod plan;
mod restart_rule;
mod search;
mod serve;

use std::env;
use std::process::ExitCode;

use crate::drivers_file::CheckExit;
use crate::drivers_file::Refreshed;

const SERVE: &str = "serve";
const CHECK: &str = "check";
const USAGE_EXIT: u8 = 2;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    match env::args().nth(1).as_deref() {
        Some(SERVE) => served(),
        Some(CHECK) => checked(),
        _ => {
            log::error!("usage: mars-store serve | mars-store check");
            ExitCode::from(USAGE_EXIT)
        }
    }
}

fn served() -> ExitCode {
    match serve::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("talking to mars-core: {error}");
            ExitCode::FAILURE
        }
    }
}

fn checked() -> ExitCode {
    match drivers_file::refreshed_when_stale() {
        Ok(Refreshed::AlreadyFresh) => ExitCode::SUCCESS,
        Ok(Refreshed::Unchanged) => {
            log::info!("the driver catalog has not changed");
            ExitCode::SUCCESS
        }
        Ok(Refreshed::Downloaded) => {
            log::info!("the driver catalog is up to date");
            ExitCode::SUCCESS
        }
        Err(error) => match error.exit() {
            CheckExit::Success => {
                log::info!("the driver catalog is kept: {error}");
                ExitCode::SUCCESS
            }
            CheckExit::Failure => {
                log::error!("the driver catalog is kept: {error}");
                ExitCode::FAILURE
            }
        },
    }
}
