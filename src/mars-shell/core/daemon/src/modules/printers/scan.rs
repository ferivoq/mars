use tokio::sync::mpsc::Sender;
use tokio::task::JoinSet;

use super::destinations;
use super::jobs::{self, Job};
use super::printer::Printer;
use crate::mailbox::CmdError;

const READ_AT_ONCE: usize = 4;

#[derive(Debug)]
pub(super) enum News {
    Listed(Vec<Printer>, Vec<Job>),
    Unavailable(CmdError),
    Read(Box<Printer>),
}

pub(super) async fn scan(known: Vec<Printer>, news: Sender<News>) {
    let (printers, jobs) = match listed(known).await {
        Ok(listed) => listed,
        Err(error) => {
            news.send(News::Unavailable(error)).await.ok();
            return;
        }
    };
    if news
        .send(News::Listed(printers.clone(), jobs))
        .await
        .is_err()
    {
        return;
    }
    let mut waiting = printers.into_iter();
    let mut reading: JoinSet<Printer> = JoinSet::new();
    for printer in waiting.by_ref().take(READ_AT_ONCE) {
        reading.spawn(printer.read());
    }
    while let Some(read) = reading.join_next().await {
        if let Some(printer) = waiting.next() {
            reading.spawn(printer.read());
        }
        let Ok(printer) = read else { continue };
        if news.send(News::Read(Box::new(printer))).await.is_err() {
            return;
        }
    }
}

async fn listed(known: Vec<Printer>) -> Result<(Vec<Printer>, Vec<Job>), CmdError> {
    let destinations = destinations::all().await?;
    let jobs = jobs::mine().await?;
    let printers = destinations
        .iter()
        .map(|destination| {
            known
                .iter()
                .find(|printer| printer.is(destination))
                .cloned()
                .unwrap_or_else(|| Printer::unread(destination))
        })
        .collect();
    Ok((printers, jobs))
}
