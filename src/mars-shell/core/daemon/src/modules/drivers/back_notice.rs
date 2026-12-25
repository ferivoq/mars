use serde_json::Value;

use super::notice;
use super::places::Places;
use super::trial_file::Off;
use crate::hub::Hub;
use crate::util::offered_record;

#[derive(Debug, PartialEq)]
pub(super) enum BackChange {
    Tell { at: i64, note: Value },
    Withdraw,
}

#[derive(Default)]
pub(super) struct BackNotice {
    told_for: Option<i64>,
}

impl BackNotice {
    pub(super) fn change(&mut self, off: Option<&Off>) -> Option<BackChange> {
        let Some((at, note)) = off.and_then(|off| Some((off.at, notice::back_note(off.why)?)))
        else {
            return self.told_for.take().map(|_| BackChange::Withdraw);
        };
        if self.told_for.replace(at) == Some(at) {
            return None;
        }
        Some(BackChange::Tell { at, note })
    }
}

pub(super) async fn tell_once(hub: Hub, places: Places, at: i64, note: Value) {
    let record = places.back_record().clone();
    let reading = record.clone();
    let told = match tokio::task::spawn_blocking(move || reading.read()).await {
        Ok(Ok(told)) => told,
        Ok(Err(error)) => return log::warn!("drivers: not saying the driver went back: {error}"),
        Err(error) => return log::warn!("drivers: reading what was told: {error}"),
    };
    let id = at.to_string();
    if told.contains(&id)
        || !offered_record::note_posted(&hub, note, "drivers: saying the driver went back").await
    {
        return;
    }
    let written = tokio::task::spawn_blocking(move || record.remember(&told, &[id].into())).await;
    match written {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::warn!("drivers: remembering that the driver went back: {error}"),
        Err(error) => log::warn!("drivers: remembering that the driver went back: {error}"),
    }
}
