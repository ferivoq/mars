use std::future;

use futures_util::StreamExt;
use zbus::message::Type;
use zbus::{MatchRule, MessageStream};

use super::destinations;
use super::ipp::Group;
use super::jobs;
use super::options_file::OptionsFile;
use super::requests::Request;
use crate::mailbox::CmdError;
use crate::module::Ctx;
use crate::util::objmgr;
use crate::util::xdg;

const NOTIFIER: &str = "org.cups.cupsd.Notifier";
const JOB_CREATED: &str = "JobCreated";
const NEVER_ENDS: i64 = 0;
const QUEUED_SIGNALS: usize = 4;
const SUBSCRIBED_MARK: &str = "mars/printers-subscribed";

pub(super) struct LastUsed {
    jobs_created: Option<MessageStream>,
}

impl LastUsed {
    pub(super) async fn watch(ctx: &Ctx) -> LastUsed {
        if !ctx.reaches_the_session() || ctx.acting().is_err() {
            return LastUsed { jobs_created: None };
        }
        let jobs_created = stream()
            .await
            .inspect_err(|error| log::info!("printers: not following print jobs: {error}"))
            .ok();
        let watching = LastUsed { jobs_created };
        if !xdg::state().join(SUBSCRIBED_MARK).exists() {
            watching.keep_subscribed(ctx);
        }
        watching
    }

    pub(super) fn keep_subscribed(&self, ctx: &Ctx) {
        if self.jobs_created.is_none() {
            return;
        }
        ctx.spawn(async {
            if let Err(error) = subscribe().await {
                log::info!("printers: the default won't follow new jobs: {}", error.msg);
            }
        });
    }

    pub(super) async fn printed(&mut self) -> Option<()> {
        let Some(jobs_created) = self.jobs_created.as_mut() else {
            return future::pending().await;
        };
        if jobs_created.next().await.is_none() {
            log::warn!("printers: the bus closed; the default no longer follows new jobs");
            self.jobs_created = None;
            return None;
        }
        Some(())
    }
}

pub(super) fn make_default(ctx: &Ctx, options: OptionsFile) {
    ctx.spawn(async move {
        if let Err(error) = default_to_newest_job(&options).await {
            log::info!("printers: the default stays: {}", error.msg);
        }
    });
}

async fn stream() -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(NOTIFIER)?
        .member(JOB_CREATED)?
        .build();
    let connection = objmgr::system_bus().await?;
    MessageStream::for_match_rule(rule, &connection, Some(QUEUED_SIGNALS)).await
}

async fn subscribe() -> Result<(), CmdError> {
    destinations::all().await?;
    let subscriptions = Request::Subscriptions.ask_scheduler().await?;
    if !subscriptions.iter().any(tells_of_every_new_job) {
        Request::Subscribe.ask_scheduler().await?;
    }
    let mark = xdg::state().join(SUBSCRIBED_MARK);
    if let Some(folder) = mark.parent() {
        let marked = match tokio::fs::create_dir_all(folder).await {
            Ok(()) => tokio::fs::write(&mark, "").await,
            Err(error) => Err(error),
        };
        marked.map_err(|error| CmdError::new("failed", error.to_string()))?;
    }
    Ok(())
}

fn tells_of_every_new_job(subscription: &Group) -> bool {
    let over_dbus = subscription
        .text("notify-recipient-uri")
        .is_some_and(|recipient| recipient.starts_with("dbus:"));
    over_dbus
        && subscription.number("notify-lease-duration") == Some(NEVER_ENDS)
        && subscription.texts("notify-events").contains(&"job-created")
}

async fn default_to_newest_job(options: &OptionsFile) -> Result<(), CmdError> {
    let jobs = jobs::mine().await?;
    let Some(job) = jobs::newest(&jobs) else {
        return Ok(());
    };
    options.make_default(&job.queue).await
}
