use serde_json::{Value, json};

use super::jobs::{self, Job};
use super::printer::Printer;

#[derive(Debug, Default)]
pub(super) struct Known {
    read: bool,
    unavailable: Option<String>,
    printers: Vec<Printer>,
    jobs: Vec<Job>,
}

impl Known {
    pub(super) fn listed(&mut self, printers: Vec<Printer>, jobs: Vec<Job>) {
        *self = Known {
            read: true,
            unavailable: None,
            printers,
            jobs,
        };
    }

    pub(super) fn printers(&self) -> Vec<Printer> {
        self.printers.clone()
    }

    pub(super) fn cannot_list(&mut self, why: String) {
        *self = Known {
            read: true,
            unavailable: Some(why),
            ..Known::default()
        };
    }

    pub(super) fn found(&mut self, printer: Printer) {
        if let Some(known) = self
            .printers
            .iter_mut()
            .find(|known| known.queue == printer.queue)
        {
            *known = printer;
        }
    }

    pub(super) fn printing(&self) -> bool {
        self.jobs.iter().any(Job::unfinished)
    }

    pub(super) fn printer(&self, queue: &str) -> Option<&Printer> {
        self.printers.iter().find(|printer| printer.queue == queue)
    }

    pub(super) fn has_job(&self, id: i64) -> bool {
        self.jobs.iter().any(|job| job.id == id && job.unfinished())
    }

    fn active(&self) -> (Option<&str>, &'static str) {
        let here = |job: &&Job| self.printer(&job.queue).is_some();
        if let Some(job) = self.jobs.iter().filter(here).find(|job| job.unfinished()) {
            return (Some(&job.queue), "printing");
        }
        if let Some(job) = jobs::newest(&self.jobs).filter(here) {
            return (Some(&job.queue), "last");
        }
        let first = self.printers.first();
        (first.map(|printer| printer.queue.as_str()), "found")
    }

    pub(super) fn told(&self) -> Value {
        let printers: Vec<Value> = self.printers.iter().map(Printer::told).collect();
        let unfinished: Vec<Value> = self
            .jobs
            .iter()
            .filter(|job| job.unfinished())
            .map(Job::told)
            .collect();
        let (active, why) = self.active();
        json!({
            "read": self.read,
            "unavailable": self.unavailable,
            "printers": printers,
            "jobs": unfinished,
            "active": active,
            "why": why,
        })
    }
}
