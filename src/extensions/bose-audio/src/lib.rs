mod allowed;
#[cfg(test)]
mod captures;
mod choices;
mod frame;
mod headset;
mod model;
mod readings;
mod request;

use std::process::ExitCode;

use headset::Headset;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Headset>()
}
