use std::fs;
use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};
use tokio::sync::oneshot::error::RecvError;

use mars_core_proto::Role;

use crate::hub::{ClientId, Hub};
use crate::mailbox::CmdError;
use crate::util::remove_if_present;

const LID_AWAKE: &str = "lid-awake";
pub(super) const INHIBITORS_TOPIC: &str = "power.inhibitors";
pub(super) const LID_TOPIC: &str = "arrangement.lid";

#[derive(Clone, PartialEq, Eq)]
struct Asked {
    lid: bool,
    why: String,
}

pub(super) struct Awake {
    dir: PathBuf,
    hub: Hub,
    client: ClientId,
    hold: Option<u64>,
    asked: Option<Asked>,
    lid_shut: Option<bool>,
}

impl Awake {
    pub(super) fn new(dir: PathBuf, hub: Hub) -> Awake {
        let (client, _) = hub.add_client(Role::Ctl);
        Awake {
            dir,
            hub,
            client,
            hold: None,
            asked: None,
            lid_shut: None,
        }
    }

    pub(super) fn lid_awake(&self) -> bool {
        self.dir.join(LID_AWAKE).exists()
    }

    pub(super) fn set_lid_awake(&self, on: bool) -> io::Result<()> {
        let armed = self.dir.join(LID_AWAKE);
        if on {
            fs::create_dir_all(&self.dir)?;
            fs::write(armed, b"")
        } else {
            remove_if_present(&armed)
        }
    }

    pub(super) async fn held_for(&mut self, why: Option<String>) {
        let wanted = why.map(|why| Asked {
            lid: self.lid_awake(),
            why,
        });
        if wanted == self.asked {
            return;
        }
        let done = match (&wanted, self.hold) {
            (None, Some(id)) => {
                let released = self.ask("power.release", json!({"id": id})).await.is_some();
                if released {
                    self.hold = None;
                }
                released
            }
            (Some(asked), held) => {
                let what = if asked.lid {
                    json!(["sleep", "lid"])
                } else {
                    json!(["sleep"])
                };
                let mut args = json!({"what": what, "why": asked.why});
                if let Some(id) = held {
                    args["id"] = id.into();
                }
                let made = self.ask("power.inhibit", args).await;
                let made = made.and_then(|answer| answer["id"].as_u64());
                if made.is_some() {
                    self.hold = made;
                }
                made.is_some()
            }
            (None, None) => true,
        };
        self.asked = if done { wanted } else { None };
    }

    async fn ask(&self, verb: &str, args: Value) -> Option<Value> {
        answered(verb, self.hub.ask_from(self.client, verb, args).await)
    }

    pub(super) fn forget_unlisted_hold(&mut self, inhibitors: &Value) {
        let Some(id) = self.hold else {
            return;
        };
        if !listed(inhibitors, id) {
            self.hold = None;
            self.asked = None;
        }
    }

    pub(super) fn lid_seen(&mut self, shut: bool) -> bool {
        opened(self.lid_shut.replace(shut), shut)
    }
}

fn listed(inhibitors: &Value, id: u64) -> bool {
    inhibitors["held"]
        .as_array()
        .is_some_and(|held| held.iter().any(|hold| hold["id"] == id))
}

fn opened(was_shut: Option<bool>, shut: bool) -> bool {
    was_shut == Some(true) && !shut
}

fn answered(verb: &str, answer: Result<Result<Value, CmdError>, RecvError>) -> Option<Value> {
    match answer {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            log::warn!("claude: {verb}: {}", error.msg);
            None
        }
        Err(error) => {
            log::warn!("claude: {verb}: {error}");
            None
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.hub.drop_client(self.client);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lid_opens_only_after_it_was_seen_shut() {
        assert!(opened(Some(true), false));
        assert!(!opened(None, false));
        assert!(!opened(Some(false), false));
        assert!(!opened(Some(true), true));
    }

    #[test]
    fn a_hold_counts_as_listed_only_by_its_own_id() {
        assert!(listed(&json!({"held": [{"id": 8}, {"id": 7}]}), 7));
        assert!(!listed(&json!({"held": [{"id": 8}]}), 7));
        assert!(!listed(&json!({}), 7));
    }
}
