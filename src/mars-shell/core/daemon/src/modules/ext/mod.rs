mod link;
mod manifest;
mod session;
#[cfg(test)]
mod tests;
mod triggers;

use std::collections::BTreeMap;
use std::sync::Arc;

use mars_core_proto::Kind;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::task::JoinSet;

use crate::hooks::Hooks;
use crate::mailbox::{CAPACITY, Cmd, CmdError};
use crate::module::{BoxFuture, Ctx, Module};
use crate::modules::bar::ExtensionItem;
use link::Link;
use manifest::Manifest;

const ID: &str = "ext";
pub(super) const TOPIC: &str = "ext";

pub struct Extensions {
    installed: Vec<Arc<Manifest>>,
    hooks: Hooks,
}

impl Extensions {
    #[must_use]
    pub fn installed(hooks: Hooks) -> Extensions {
        Extensions {
            installed: manifest::read_installed(&manifest::folder())
                .into_iter()
                .map(Arc::new)
                .collect(),
            hooks,
        }
    }

    #[must_use]
    pub fn bar_items(&self) -> Vec<ExtensionItem> {
        self.installed
            .iter()
            .filter_map(|manifest| {
                Some(ExtensionItem {
                    id: manifest.surface(),
                    run: manifest.bar()?,
                })
            })
            .collect()
    }
}

#[must_use]
fn shown(installed: &[Arc<Manifest>]) -> Value {
    let rows: Vec<Value> = installed
        .iter()
        .map(|manifest| {
            let parts: Vec<Value> = manifest
                .parts
                .iter()
                .map(|part| {
                    json!({
                        "name": part.name,
                        "surface": manifest.part_surface(part),
                        "file": part.file,
                        "layer": part.layer.word(),
                    })
                })
                .collect();
            json!({
                "id": manifest.id,
                "surface": manifest.surface(),
                "name": manifest.name,
                "parts": parts,
            })
        })
        .collect();
    json!({ "installed": rows })
}

impl Module for Extensions {
    fn id(&self) -> &'static str {
        ID
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        let own = self.installed.iter().flat_map(|manifest| {
            manifest
                .topics
                .iter()
                .map(|(name, kind)| (manifest.topic(name), *kind))
        });
        std::iter::once((TOPIC.to_string(), Kind::State))
            .chain(own)
            .collect()
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        let installed = self.installed.clone();
        let hooks = self.hooks.clone();
        Box::pin(async move {
            ctx.state(TOPIC, shown(&installed));
            if ctx.acting().is_err() {
                return ctx.refuse_every_command().await;
            }
            let mut links = JoinSet::new();
            let mut senders = BTreeMap::new();
            for manifest in installed {
                let (sender, commands) = mpsc::channel(CAPACITY);
                senders.insert(manifest.id.clone(), (Arc::clone(&manifest), sender));
                links.spawn(
                    Link {
                        ctx: ctx.clone(),
                        hooks: hooks.clone(),
                        manifest,
                        commands,
                    }
                    .run(),
                );
            }
            loop {
                tokio::select! {
                    cmd = ctx.cmd() => route(&senders, cmd),
                    Some(ended) = links.join_next() => log_link_end(ended),
                }
            }
        })
    }
}

fn log_link_end(ended: Result<(), tokio::task::JoinError>) {
    if let Err(error) = ended {
        log::warn!("an extension's link panicked: {error}");
    }
}

type Senders = BTreeMap<String, (Arc<Manifest>, mpsc::Sender<Cmd>)>;

fn route(senders: &Senders, cmd: Cmd) {
    let Some((id, verb)) = cmd
        .verb
        .strip_prefix(manifest::EXTENSION_NAMESPACE)
        .and_then(|rest| rest.split_once('.'))
    else {
        let error = CmdError::unknown(format!("no command {}", cmd.verb));
        return cmd.reply.err(error);
    };
    let Some((manifest, sender)) = senders.get(id) else {
        let error = CmdError::unknown(format!("no extension {id} is installed"));
        return cmd.reply.err(error);
    };
    if !manifest.commands.contains(verb) {
        let error = CmdError::unknown(format!("{} has no command {verb}", manifest.name));
        return cmd.reply.err(error);
    }
    match sender.try_send(cmd) {
        Ok(()) => {}
        Err(TrySendError::Full(cmd)) => cmd.reply.err(CmdError::new(
            "busy",
            format!("{} has {CAPACITY} commands waiting", manifest.name),
        )),
        Err(TrySendError::Closed(cmd)) => cmd
            .reply
            .err(CmdError::unavailable(format!("{} stopped", manifest.name))),
    }
}
