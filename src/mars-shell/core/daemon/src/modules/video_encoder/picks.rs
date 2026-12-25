use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::future;
use std::path::PathBuf;

use mars_core_proto::video_encoder::{FAMILY_ARG, FORGET, Family, PICK, VideoEncoder};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task;
use tokio::task::JoinSet;

use super::stamp::Stamp;
use super::trial;
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::module::Ctx;
use crate::util::system_root;

const FAILED: &str = "failed";
const NO_WORKING_ENCODER: &str = "this computer has no working video encoder";

struct Kept {
    stamp: Stamp,
    encoder: VideoEncoder,
}

struct Tried {
    family: Family,
    stamp: Stamp,
    encoder: Option<VideoEncoder>,
}

enum Heard {
    Command(Cmd),
    Tried(Tried),
}

pub(super) struct Picks {
    ctx: Ctx,
    system_root: PathBuf,
    kept: HashMap<Family, Kept>,
    waiting: HashMap<Family, Vec<Reply>>,
    trials: JoinSet<Tried>,
}

impl Picks {
    #[must_use]
    pub(super) fn new(ctx: Ctx) -> Picks {
        Picks {
            ctx,
            system_root: system_root(),
            kept: HashMap::new(),
            waiting: HashMap::new(),
            trials: JoinSet::new(),
        }
    }

    pub(super) async fn answer_next(&mut self) {
        let heard = tokio::select! {
            cmd = self.ctx.cmd() => Heard::Command(cmd),
            tried = next_tried(&mut self.trials) => Heard::Tried(tried),
        };
        match heard {
            Heard::Command(cmd) => self.answer(cmd).await,
            Heard::Tried(tried) => self.answer_waiting(tried),
        }
    }

    async fn answer(&mut self, cmd: Cmd) {
        if !matches!(cmd.verb.as_str(), PICK | FORGET) {
            let unknown = CmdError::unknown(format!("no command {}", cmd.verb));
            return cmd.reply.err(unknown);
        }
        let family = match asked_family(&cmd.args) {
            Ok(family) => family,
            Err(error) => return cmd.reply.err(error),
        };
        if cmd.verb == PICK {
            self.pick(family, cmd.reply).await;
        } else {
            self.kept.remove(&family);
            cmd.reply.ok(json!({}));
        }
    }

    async fn pick(&mut self, family: Family, reply: Reply) {
        let stamp = self.stamp_now().await;
        if let Some(kept) = self.kept.get(&family)
            && kept.stamp == stamp
        {
            return reply.ok(wire(&kept.encoder));
        }
        match self.waiting.entry(family) {
            Entry::Occupied(mut waiting) => waiting.get_mut().push(reply),
            Entry::Vacant(nobody_yet) => {
                nobody_yet.insert(vec![reply]);
                self.trials
                    .spawn(tried_under(stamp, family, self.system_root.clone()));
            }
        }
    }

    async fn stamp_now(&self) -> Stamp {
        let system_root = self.system_root.clone();
        task::spawn_blocking(move || Stamp::read(&system_root))
            .await
            .expect("reading the stamp never panics")
    }

    fn answer_waiting(&mut self, tried: Tried) {
        let answer = match &tried.encoder {
            Some(encoder) => Ok(wire(encoder)),
            None => Err(CmdError::new(FAILED, NO_WORKING_ENCODER.into())),
        };
        for reply in self.waiting.remove(&tried.family).unwrap_or_default() {
            reply.send(answer.clone());
        }
        if let Some(encoder) = tried.encoder {
            let kept = Kept {
                stamp: tried.stamp,
                encoder,
            };
            self.kept.insert(tried.family, kept);
        }
    }
}

fn asked_family(args: &Value) -> Result<Family, CmdError> {
    Family::deserialize(&args[FAMILY_ARG])
        .map_err(|_| CmdError::bad_request(format!("{FAMILY_ARG}: \"ffmpeg\" or \"gstreamer\"")))
}

fn wire(encoder: &VideoEncoder) -> Value {
    serde_json::to_value(encoder).expect("a video encoder is text, a UTF-8 path and a flag")
}

async fn tried_under(stamp: Stamp, family: Family, system_root: PathBuf) -> Tried {
    let render_nodes = stamp.render_nodes.clone();
    let encoder = trial::first_working(family, system_root, render_nodes).await;
    Tried {
        family,
        stamp,
        encoder,
    }
}

async fn next_tried(trials: &mut JoinSet<Tried>) -> Tried {
    match trials.join_next().await {
        Some(joined) => joined.expect("a trial never panics"),
        None => future::pending().await,
    }
}
