mod candidates;
mod child;
mod picks;
mod registry;
mod stamp;
#[cfg(test)]
mod tests;
mod trial;
mod va_elements;

use std::time::Duration;

use mars_core_proto::video_encoder::{FAMILY_ARG, PICK};
use serde_json::Value;

use crate::module::{BoxFuture, Ctx, DEFAULT_COMMAND_TIMEOUT, Module};
use picks::Picks;

pub struct VideoEncoders;

impl Module for VideoEncoders {
    fn id(&self) -> &'static str {
        "video_encoder"
    }

    fn timeout(&self, verb: &str) -> Option<Duration> {
        (verb != PICK).then_some(DEFAULT_COMMAND_TIMEOUT)
    }

    fn latest_key(&self, verb: &str, args: &Value) -> Option<String> {
        Some(format!("{verb} {}", args[FAMILY_ARG]))
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            let mut picks = Picks::new(ctx);
            loop {
                picks.answer_next().await;
            }
        })
    }
}
