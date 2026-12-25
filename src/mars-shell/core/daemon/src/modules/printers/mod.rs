mod choices;
mod commands;
mod destinations;
mod device;
mod following;
mod ipp;
mod jobs;
mod known;
mod last_used;
mod options_file;
mod picture;
mod printer;
mod requests;
mod scan;
mod tools;

use std::time::Duration;

use mars_core_proto::Kind;
use serde_json::Value;

use crate::module::{BoxFuture, Ctx, DEFAULT_COMMAND_TIMEOUT, Module};
use following::Following;

pub struct Printers;

impl Module for Printers {
    fn id(&self) -> &'static str {
        "printers"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(following::TOPIC.into(), Kind::State)]
    }

    fn timeout(&self, verb: &str) -> Option<Duration> {
        let asks_for_a_password = matches!(verb, "printers.add" | "printers.remove");
        (!asks_for_a_password).then_some(DEFAULT_COMMAND_TIMEOUT)
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move { Following::default().run(&ctx).await })
    }
}
