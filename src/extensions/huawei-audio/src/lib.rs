mod about;
mod battery;
#[cfg(test)]
mod captures;
mod earbuds;
mod forbidden;
mod frame;
mod gesture;
mod heard;
mod ids;
mod model;
mod picks;
mod request;
mod switch;

use std::process::ExitCode;

use earbuds::Earbuds;

#[must_use]
pub fn run() -> ExitCode {
    mars_ext_accessory::run::<Earbuds>()
}
