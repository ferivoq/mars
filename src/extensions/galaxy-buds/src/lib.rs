mod about;
mod buds;
#[cfg(test)]
mod captures;
mod choices;
mod forbidden;
mod frame;
mod gestures;
mod message;
mod model;
mod settings;
mod status_layout;
mod switch;

use std::process::ExitCode;

use buds::Buds;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Buds>()
}
