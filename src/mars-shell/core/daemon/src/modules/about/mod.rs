mod graphics;
mod hardware;
pub mod hardware_fixes;
mod machine;
mod name;
mod processor;
pub mod report;
pub mod software;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use serde_json::json;

use crate::args;
use crate::mailbox::Cmd;
use crate::mailbox::CmdError;
use crate::module::BoxFuture;
use crate::module::Ctx;
use crate::module::DEFAULT_COMMAND_TIMEOUT;
use crate::module::Module;
use crate::util;
use hardware::Hardware;
use name::Names;

pub use graphics::marketing_name;
pub use machine::{is_laptop, model};
pub use processor::without_trademarks;

const RENAME: &str = "about.rename";

pub struct About;

impl Module for About {
    fn id(&self) -> &'static str {
        "about"
    }

    fn timeout(&self, verb: &str) -> Option<Duration> {
        (verb != RENAME).then_some(DEFAULT_COMMAND_TIMEOUT)
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            let known = report::Known::default();
            loop {
                let cmd = ctx.cmd().await;
                answer(&ctx, &known, cmd);
            }
        })
    }
}

fn answer(ctx: &Ctx, known: &report::Known, cmd: Cmd) {
    let root = util::system_root();
    let known = known.clone();
    let Cmd {
        verb, args, reply, ..
    } = cmd;
    match verb.as_str() {
        "about.read" => {
            ctx.spawn(async move { reply.send(facts(root).await) });
        }
        RENAME => match ctx.acting() {
            Ok(()) => {
                ctx.spawn(async move { reply.send(renamed(root, args).await) });
            }
            Err(error) => reply.err(error),
        },
        "about.report" => {
            ctx.spawn(async move { reply.send(report::sections(root, known).await) });
        }
        "about.report_text" => {
            ctx.spawn(async move { reply.send(report::composed(root, known, args).await) });
        }
        "about.report_save" => match ctx.acting() {
            Ok(()) => {
                ctx.spawn(async move { reply.send(report::saved(args).await) });
            }
            Err(error) => reply.err(error),
        },
        _ => reply.err(CmdError::unknown(format!("no command {verb}"))),
    }
}

async fn renamed(root: PathBuf, request: Value) -> Result<Value, CmdError> {
    let wanted = args::text(&request, "name")?;
    let now = tokio::task::spawn_blocking(move || Names::read(&root))
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?;
    let name = name::rename(wanted, &now).await?;
    Ok(json!({"name": name}))
}

async fn facts(root: PathBuf) -> Result<Value, CmdError> {
    let mut facts = tokio::task::spawn_blocking(move || {
        let mut facts = Hardware::read(&root).to_json();
        facts["name"] = json!(Names::read(&root).shown());
        facts["os"] = software::os_json();
        facts["kernel"] = json!(software::kernel_release());
        facts
    })
    .await
    .map_err(|error| CmdError::new("internal", error.to_string()))?;
    facts["mars"] = software::mars_json().await;
    facts["hyprland"] = json!(software::hyprland_version().await);
    Ok(facts)
}
