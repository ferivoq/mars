mod colour;
mod dualsense;
mod idle;
mod look;
mod node;
mod pad;
mod rainbow;
mod roll;
mod sample;
mod saved;
mod settings;
mod users;

use std::process::ExitCode;

use dualsense::DualSense;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<DualSense>()
}
