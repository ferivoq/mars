mod config_watch;
mod following;
mod joining;
mod listening;
mod page;
mod ports;
mod root_half;
mod words;

use std::time::Duration;

use mars_core_proto::Kind;
use serde_json::Value;

use crate::module::{BoxFuture, Ctx, Module};
use following::Following;
use root_half::RootHalf;

pub struct Firewall;

impl Module for Firewall {
    fn id(&self) -> &'static str {
        "firewall"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(following::TOPIC.into(), Kind::State)]
    }

    fn timeout(&self, _verb: &str) -> Option<Duration> {
        None
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(
            async move { Box::pin(Following::new(RootHalf::of_system(), &ctx).run(&ctx)).await },
        )
    }
}
