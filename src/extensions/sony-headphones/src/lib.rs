#[cfg(test)]
mod captures;
mod choices;
mod forbidden;
mod frame;
mod functions;
mod headphones;
mod heard;
mod ids;
mod noise;
mod readings;
mod request;

use std::process::ExitCode;

use headphones::Headphones;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Headphones>()
}
