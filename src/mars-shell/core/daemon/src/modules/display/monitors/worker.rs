use tokio::sync::mpsc;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use super::ddc;
use super::ddc::Detected;
use super::news::News;
use super::news::Written;
use crate::module::Ctx;

pub(super) struct Worker {
    target: watch::Sender<i64>,
    task: AbortHandle,
}

impl Worker {
    pub(super) fn start(
        ctx: &Ctx,
        found: Detected,
        written: i64,
        news: mpsc::UnboundedSender<News>,
    ) -> Worker {
        let (target, wanted) = watch::channel(written);
        let task = ctx.spawn(write_newest(found, wanted, news)).abort_handle();
        Worker { target, task }
    }

    pub(super) fn aim(&self, level: i64) {
        self.target.send_modify(|target| *target = level);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn write_newest(
    found: Detected,
    mut wanted: watch::Receiver<i64>,
    news: mpsc::UnboundedSender<News>,
) {
    while wanted.changed().await.is_ok() {
        let level = *wanted.borrow_and_update();
        let outcome = ddc::set_brightness(found.bus, level).await;
        let written = Written {
            found: found.clone(),
            level,
            outcome,
        };
        if news.send(News::Wrote(written)).is_err() {
            return;
        }
    }
}
