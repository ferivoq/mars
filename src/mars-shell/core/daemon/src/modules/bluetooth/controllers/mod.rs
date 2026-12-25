mod nodes;
#[cfg(test)]
mod tests;
mod users;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use mars_core_proto::Kind;
use serde_json::json;
use tokio::task;
use tokio::time;

use crate::mailbox::CmdError;
use crate::module::{BoxFuture, Ctx, Module};
use crate::util::inotify::{Inotify, Watch};
use crate::util::system_root;
use users::User;

pub struct Controllers;

const ID: &str = "bluetooth-controllers";
const TOPIC: &str = "bluetooth-controllers";
const SETTLES_FOR: Duration = Duration::from_millis(500);

type Users = BTreeMap<String, User>;

impl Module for Controllers {
    fn id(&self) -> &'static str {
        ID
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
            loop {
                publish(&ctx, &Users::new());
                tokio::select! {
                    wanted = followed.wait_for(|followed| *followed) => { wanted?; }
                    () = refuse_a_command(&ctx) => continue,
                }
                loop {
                    tokio::select! {
                        ended = follow_users(&ctx) => return ended,
                        unwanted = followed.wait_for(|followed| !*followed) => {
                            unwanted?;
                            break;
                        }
                        () = refuse_a_command(&ctx) => {}
                    }
                }
            }
        })
    }
}

fn publish(ctx: &Ctx, users: &Users) {
    ctx.state(TOPIC, json!({ "users": users }));
}

async fn refuse_a_command(ctx: &Ctx) {
    let cmd = ctx.cmd().await;
    let unknown = CmdError::unknown(format!("no command {}", cmd.verb));
    cmd.reply.err(unknown);
}

async fn follow_users(ctx: &Ctx) -> anyhow::Result<()> {
    let root = system_root();
    let changes = Inotify::new()?;
    changes.add(
        &root.join(nodes::FOLDER),
        Watch::CREATE | Watch::DELETE | Watch::ATTRIB,
    )?;
    loop {
        let looked_in = root.clone();
        let nodes = task::spawn_blocking(move || nodes::of_controllers(&looked_in)).await?;
        for node in nodes.values() {
            let used = Watch::OPEN | Watch::CLOSE_WRITE | Watch::CLOSE_NOWRITE;
            if let Err(error) = changes.add(node, used) {
                log::debug!("{ID}: {} can't be followed: {error}", node.display());
            }
        }
        let processes = root.join("proc");
        let users = task::spawn_blocking(move || users_of(&processes, &nodes)).await?;
        publish(ctx, &users);
        changes.events().await?;
        time::sleep(SETTLES_FOR).await;
    }
}

fn users_of(processes: &Path, nodes: &nodes::Nodes) -> Users {
    if nodes.is_empty() {
        return Users::new();
    }
    let mut users = Users::new();
    for (address, node) in nodes {
        if let Some(user) = users::user_of(processes, node) {
            users.insert(address.clone(), user);
        }
    }
    users
}
