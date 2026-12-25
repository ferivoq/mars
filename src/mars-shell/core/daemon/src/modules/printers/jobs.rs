use std::env;

use serde_json::{Value, json};

use super::ipp::Group;
use super::requests::Request;
use crate::mailbox::CmdError;

const PENDING: i64 = 3;
const HELD: i64 = 4;
const PROCESSING: i64 = 5;
const STOPPED: i64 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Waiting,
    Printing,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Job {
    pub(super) id: i64,
    pub(super) queue: String,
    title: String,
    progress: Progress,
    pages_done: i64,
}

impl Job {
    pub(super) fn unfinished(&self) -> bool {
        self.progress != Progress::Done
    }

    pub(super) fn told(&self) -> Value {
        json!({
            "id": self.id,
            "printer": self.queue,
            "title": self.title,
            "printing": self.progress == Progress::Printing,
            "pages_done": self.pages_done,
        })
    }

    fn of(attributes: &Group, user: &str) -> Option<Job> {
        if attributes.text("job-originating-user-name") != Some(user) {
            return None;
        }
        let queue = attributes.text("job-printer-uri")?.rsplit('/').next()?;
        let progress = match attributes.number("job-state")? {
            PENDING | HELD | STOPPED => Progress::Waiting,
            PROCESSING => Progress::Printing,
            _ => Progress::Done,
        };
        Some(Job {
            id: attributes.number("job-id")?,
            queue: queue.to_string(),
            title: attributes.text("job-name").unwrap_or_default().to_string(),
            progress,
            pages_done: attributes.number("job-impressions-completed").unwrap_or(0),
        })
    }
}

pub(super) async fn mine() -> Result<Vec<Job>, CmdError> {
    let user = env::var("USER").unwrap_or_default();
    let groups = Request::Jobs.ask_scheduler().await?;
    Ok(groups
        .iter()
        .filter_map(|group| Job::of(group, &user))
        .collect())
}

pub(super) fn newest(jobs: &[Job]) -> Option<&Job> {
    jobs.iter().max_by_key(|job| job.id)
}
