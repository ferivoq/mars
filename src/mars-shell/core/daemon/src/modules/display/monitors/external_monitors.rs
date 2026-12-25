use std::collections::BTreeMap;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use super::ddc::I2cBus;
use super::found;
use super::news::Answered;
use super::news::News;
use super::news::Written;
use super::worker::Worker;
use crate::mailbox::CmdError;
use crate::module::Ctx;
use crate::modules::display::brightness_change::BrightnessChange;
use crate::util;

const FAILED_WRITES_TO_DROP: u32 = 3;

struct Monitor {
    bus: I2cBus,
    max: i64,
    target: i64,
    written: i64,
    failed_in_a_row: u32,
    worker: Worker,
}

impl Monitor {
    fn is_writing(&self) -> bool {
        self.target != self.written
    }
}

struct FindingTask {
    look_again: mpsc::UnboundedSender<()>,
    task: AbortHandle,
}

impl Drop for FindingTask {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(in crate::modules::display) struct ExternalMonitors {
    ctx: Ctx,
    known: BTreeMap<String, Monitor>,
    heard: mpsc::UnboundedReceiver<News>,
    tell: mpsc::UnboundedSender<News>,
    finder: Option<FindingTask>,
}

impl ExternalMonitors {
    #[must_use]
    pub(in crate::modules::display) fn start(ctx: &Ctx) -> ExternalMonitors {
        let (tell, heard) = mpsc::unbounded_channel();
        let finder = ctx.acting().is_ok().then(|| {
            let (look_again, asked) = mpsc::unbounded_channel();
            let finding = found::find(ctx.hub.clone(), tell.clone(), asked);
            FindingTask {
                look_again,
                task: ctx.spawn(finding).abort_handle(),
            }
        });
        ExternalMonitors {
            ctx: ctx.clone(),
            known: BTreeMap::new(),
            heard,
            tell,
            finder,
        }
    }

    pub(in crate::modules::display) fn look_again(&self) {
        if let Some(finder) = &self.finder {
            util::send_if_listening(&finder.look_again, ());
        }
    }

    pub(in crate::modules::display) async fn heard_news(&mut self) {
        let news = self
            .heard
            .recv()
            .await
            .expect("the monitors keep a sender of their own news");
        match news {
            News::Lit(lit) => self.known.retain(|connector, _| lit.contains(connector)),
            News::Answered(answered) => {
                for answer in answered {
                    self.answered(answer);
                }
            }
            News::Wrote(written) => self.wrote(written),
        }
    }

    pub(in crate::modules::display) fn change(
        &mut self,
        screen: &str,
        asked: BrightnessChange,
    ) -> Result<Value, CmdError> {
        let Some(known) = self.known.get_mut(screen) else {
            return Err(CmdError::unavailable(format!(
                "{screen} has no brightness over DDC"
            )));
        };
        let level = asked.level_after(known.target, known.max);
        if level != known.target {
            known.target = level;
            known.worker.aim(level);
        }
        Ok(json!({}))
    }

    #[must_use]
    pub(in crate::modules::display) fn published(&self) -> Value {
        if self.known.is_empty() {
            return Value::Null;
        }
        let shown: Map<String, Value> = self
            .known
            .iter()
            .map(|(connector, known)| {
                let level = known.target as f64 / known.max as f64;
                (connector.clone(), json!({"level": level, "max": known.max}))
            })
            .collect();
        Value::Object(shown)
    }

    fn answered(&mut self, answer: Answered) {
        let Answered { found, reading } = answer;
        if let Some(known) = self.known.get_mut(&found.connector)
            && known.bus == found.bus
        {
            if !known.is_writing() {
                known.target = reading.level;
                known.written = reading.level;
                known.max = reading.max;
            }
            return;
        }
        let worker = Worker::start(&self.ctx, found.clone(), reading.level, self.tell.clone());
        let monitor = Monitor {
            bus: found.bus,
            max: reading.max,
            target: reading.level,
            written: reading.level,
            failed_in_a_row: 0,
            worker,
        };
        self.known.insert(found.connector, monitor);
    }

    fn wrote(&mut self, written: Written) {
        let connector = &written.found.connector;
        let Some(known) = self
            .known
            .get_mut(connector)
            .filter(|known| known.bus == written.found.bus)
        else {
            return;
        };
        let Err(error) = written.outcome else {
            known.written = written.level;
            known.failed_in_a_row = 0;
            return;
        };
        if known.failed_in_a_row == 0 {
            log::warn!("display: setting {connector}'s brightness: {error}");
        }
        known.failed_in_a_row += 1;
        if known.target == written.level {
            known.target = known.written;
        }
        if known.failed_in_a_row >= FAILED_WRITES_TO_DROP {
            self.known.remove(connector);
        }
    }
}
