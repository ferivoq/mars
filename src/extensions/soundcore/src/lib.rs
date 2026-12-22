mod battery;
#[cfg(test)]
mod captures;
mod command;
mod equalizer;
mod forbidden;
mod frame;
mod message;
mod model;
mod modes;
mod soundcore;
mod state_layout;
mod switch;

use std::process::ExitCode;

use soundcore::Soundcore;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Soundcore>()
}
