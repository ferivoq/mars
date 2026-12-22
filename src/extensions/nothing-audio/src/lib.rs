mod allowed;
#[cfg(test)]
mod captures;
mod earphones;
mod frame;
mod message;
mod model;
mod noise;

use std::process::ExitCode;

use earphones::Earphones;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Earphones>()
}
