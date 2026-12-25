mod about;
mod advert;
mod characteristic;
mod custom_eq;
mod equalizer;
mod forbidden;
mod marshall;
mod noise;
mod pick;
mod placement;
mod preservation;
mod readings;
mod request;
mod stack;
mod switch;
mod tone;
mod two_band;

use std::process::ExitCode;

use marshall::Marshall;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Marshall>()
}
