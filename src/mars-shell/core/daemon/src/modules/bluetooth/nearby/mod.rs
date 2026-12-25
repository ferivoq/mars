mod card;
mod monitor;
#[cfg(test)]
mod pairing_mode_tests;
#[cfg(test)]
mod tests;
mod watching;

use mars_core_proto::Kind;
use serde_json::json;

use crate::mailbox::CmdError;
use crate::module::{BoxFuture, Ctx, Module};
use crate::modules::activity;
use watching::Watching;

pub struct Nearby;

const ID: &str = "bluetooth-nearby";
const TOPIC: &str = "bluetooth-nearby";
const SWITCHED: &str = "bluetooth-nearby.switched";

impl Module for Nearby {
    fn id(&self) -> &'static str {
        ID
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(TOPIC.into(), Kind::State)]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            loop {
                if activity::module_switched_off(ctx.id) {
                    ctx.state(TOPIC, json!({"on": false}));
                    wait_until_switched(&ctx).await;
                    continue;
                }
                Watching::start(&ctx).await?.until_switched_off().await?;
            }
        })
    }
}

async fn wait_until_switched(ctx: &Ctx) {
    loop {
        let cmd = ctx.cmd().await;
        if cmd.verb == SWITCHED {
            cmd.reply.ok(json!({}));
            return;
        }
        let off = CmdError::unavailable("Nearby devices is switched off".into());
        cmd.reply.err(off);
    }
}
