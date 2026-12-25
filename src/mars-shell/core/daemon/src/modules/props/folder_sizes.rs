use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rustix::fs::Access;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio::task::{self, JoinError, JoinSet};
use tokio::time::{self, Instant};

use super::size_walk::{Counts, Totals, walk_among};
use super::sizing::watched;
use crate::hub::Hub;
use crate::modules::fileops::mounts::MountKind;
use crate::modules::files::trash::MountTable;
use crate::util::jobs::{StopFlag, StopOnDrop};

const SETTLED_AFTER: Duration = Duration::from_millis(70);
pub(super) const WALKS_AT_ONCE: usize = 2;
const MOST_KEPT: usize = 512;
const KEPT_FOR: Duration = Duration::from_mins(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FolderSize {
    pub bytes: u64,
    pub partial: bool,
}

impl FolderSize {
    #[must_use]
    fn of(totals: Totals) -> FolderSize {
        FolderSize {
            bytes: totals.bytes,
            partial: totals.unreadable > 0 || totals.other_mounts > 0,
        }
    }

    #[must_use]
    fn to_wire(self) -> Value {
        json!({"bytes": self.bytes, "partial": self.partial, "done": true})
    }
}

pub(super) struct Measured {
    pub topic: String,
    pub follow: u64,
    pub size: Option<FolderSize>,
}

pub(super) struct Measuring {
    pub topic: String,
    pub follow: u64,
    pub folder: PathBuf,
    pub stop: StopFlag,
    pub turns: Arc<Semaphore>,
    pub growing_in: Option<Hub>,
}

impl Measuring {
    pub(super) async fn run(self) -> Measured {
        time::sleep(SETTLED_AFTER).await;
        let Measuring {
            topic,
            follow,
            folder,
            stop,
            turns,
            growing_in,
        } = self;
        let turn = turns
            .acquire_owned()
            .await
            .expect("the turns are never closed");
        let counts = Arc::new(Counts::default());
        let walking = {
            let counts = Arc::clone(&counts);
            task::spawn_blocking(move || {
                let measured = measure(&MountTable::read(), &folder, &counts, &stop);
                drop(turn);
                measured
            })
        };
        let measured = watched(walking, &counts, |totals| {
            if let Some(hub) = &growing_in
                && totals.bytes > 0
            {
                hub.set_state(
                    &topic,
                    json!({"bytes": totals.bytes, "partial": false, "done": false}),
                );
            }
        })
        .await;
        let size = measured.flatten();
        Measured {
            topic,
            follow,
            size,
        }
    }
}

fn is_open_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|facts| facts.is_dir())
        && rustix::fs::access(path, Access::READ_OK | Access::EXEC_OK).is_ok()
}

#[must_use]
pub(super) fn measure(
    table: &MountTable,
    folder: &Path,
    counts: &Counts,
    stop: &StopFlag,
) -> Option<FolderSize> {
    let real = table.real_entry(folder);
    let hangs_or_is_made_up = table.mount_of(&real).is_some_and(|mount| {
        MountKind::from_file_system(&mount.file_system).known_by_its_path_only()
    });
    if hangs_or_is_made_up || !is_open_folder(&real) {
        return None;
    }
    walk_among(table, &[&real], counts, stop);
    if stop.is_set() {
        return None;
    }
    Some(FolderSize::of(counts.totals()))
}

struct Kept {
    size: FolderSize,
    used_at: Instant,
}

struct Followed {
    follow: u64,
    _stops: StopOnDrop,
}

pub(super) struct FolderSizes {
    hub: Hub,
    turns: Arc<Semaphore>,
    followed: HashMap<String, Followed>,
    follows: u64,
    kept: HashMap<String, Kept>,
    walks: JoinSet<Measured>,
}

impl FolderSizes {
    #[must_use]
    pub(super) fn new(hub: Hub) -> FolderSizes {
        FolderSizes {
            hub,
            turns: Arc::new(Semaphore::new(WALKS_AT_ONCE)),
            followed: HashMap::new(),
            follows: 0,
            kept: HashMap::new(),
            walks: JoinSet::new(),
        }
    }

    pub(super) fn open(&mut self, topic: &str, folder: PathBuf) {
        let known = self.kept.get(topic).map(|kept| kept.size);
        if let Some(size) = known {
            self.hub.set_state(topic, size.to_wire());
        }
        self.follows += 1;
        let follow = self.follows;
        let mut owner = StopOnDrop::default();
        let measuring = Measuring {
            topic: topic.to_string(),
            follow,
            folder,
            stop: owner.flag(),
            turns: Arc::clone(&self.turns),
            growing_in: known.is_none().then(|| self.hub.clone()),
        };
        owner.owns(self.walks.spawn(measuring.run()));
        let followed = Followed {
            follow,
            _stops: owner,
        };
        self.followed.insert(topic.to_string(), followed);
    }

    pub(super) fn close(&mut self, topic: &str) {
        self.followed.remove(topic);
        if let Some(kept) = self.kept.get_mut(topic) {
            kept.used_at = Instant::now();
        }
    }

    pub(super) async fn ended(&mut self) -> Option<Result<Measured, JoinError>> {
        self.walks.join_next().await
    }

    pub(super) fn keep(&mut self, measured: Measured) {
        let Measured {
            topic,
            follow,
            size,
        } = measured;
        let latest = self.followed.get(&topic).map(|followed| followed.follow);
        if latest.is_some_and(|latest| latest != follow) {
            return;
        }
        if latest.is_some() {
            let shown = size.map_or_else(|| json!({}), FolderSize::to_wire);
            self.hub.set_state(&topic, shown);
        }
        let Some(size) = size else {
            if latest.is_some() {
                self.kept.remove(&topic);
            }
            return;
        };
        let used_at = Instant::now();
        self.kept.insert(topic, Kept { size, used_at });
        if self.kept.len() > MOST_KEPT {
            self.forget_oldest();
        }
    }

    fn forget_oldest(&mut self) {
        let oldest = self
            .kept
            .iter()
            .min_by_key(|(_, kept)| kept.used_at)
            .map(|(topic, _)| topic.clone());
        if let Some(topic) = oldest {
            self.kept.remove(&topic);
        }
    }

    #[must_use]
    pub(super) fn forget_at(&self) -> Option<Instant> {
        self.kept
            .iter()
            .filter(|(topic, _)| !self.followed.contains_key(*topic))
            .map(|(_, kept)| kept.used_at + KEPT_FOR)
            .min()
    }

    pub(super) fn forget_unused(&mut self, now: Instant) {
        let followed = &self.followed;
        self.kept
            .retain(|topic, kept| followed.contains_key(topic) || kept.used_at + KEPT_FOR > now);
    }
}
