use mars_core_proto::Kind;
use serde_json::json;

use crate::module::{BoxFuture, Ctx, Module};
use crate::util::online::OnlineWatch;

const TOPIC: &str = "internet";

pub struct Internet;

impl Module for Internet {
    fn id(&self) -> &'static str {
        "internet"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(TOPIC.into(), Kind::State)]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            let mut followed = ctx
                .hub
                .subscribed(TOPIC)
                .expect("the module declares its topics before it runs");
            let mut watch = OnlineWatch::default();
            loop {
                if *followed.borrow_and_update() {
                    watch.start();
                } else {
                    watch.stop();
                }
                loop {
                    tokio::select! {
                        changed = followed.changed() => {
                            changed?;
                            break;
                        }
                        online = watch.changed() => {
                            ctx.state(TOPIC, json!({ "online": online }));
                        }
                        cmd = ctx.cmd() => {
                            let error = crate::mailbox::CmdError::unknown(format!("no command {}", cmd.verb));
                            cmd.reply.err(error);
                        }
                    }
                }
            }
        })
    }
}
