use std::future;
use std::io;

use super::root_half::RootHalf;
use crate::util::inotify::{self, Event, Inotify};

struct Watched {
    dir: &'static str,
    only_file: Option<&'static str>,
}

pub(super) const LINKS: &str = "run/systemd/netif/links";
const WATCHED: [Watched; 4] = [
    Watched {
        dir: "etc/ufw",
        only_file: None,
    },
    Watched {
        dir: "etc/default",
        only_file: Some("ufw"),
    },
    Watched {
        dir: "var/lib/mars",
        only_file: Some("firewall-choices.json"),
    },
    Watched {
        dir: LINKS,
        only_file: None,
    },
];

struct WatchedDir {
    descriptor: i32,
    only_file: Option<&'static str>,
}

pub(super) struct ConfigWatch {
    events: Inotify,
    dirs: Vec<WatchedDir>,
}

impl ConfigWatch {
    pub(super) fn of(root: &RootHalf) -> Option<ConfigWatch> {
        let events = Inotify::new()
            .inspect_err(|error| log::info!("firewall: not following its settings: {error}"))
            .ok()?;
        let dirs: Vec<WatchedDir> = WATCHED
            .iter()
            .filter_map(|watched| {
                let dir = root.path(watched.dir);
                let descriptor = events
                    .add(&dir, inotify::dir_changes())
                    .inspect_err(|error| {
                        log::info!("firewall: not following {}: {error}", dir.display());
                    })
                    .ok()?;
                Some(WatchedDir {
                    descriptor,
                    only_file: watched.only_file,
                })
            })
            .collect();
        (!dirs.is_empty()).then_some(ConfigWatch { events, dirs })
    }

    fn concerns(&self, event: &Event) -> bool {
        self.dirs.iter().any(|dir| {
            dir.descriptor == event.wd
                && dir
                    .only_file
                    .is_none_or(|file| event.name_text() == Some(file))
        })
    }
}

pub(super) async fn config_changed(watch: Option<&ConfigWatch>) -> io::Result<bool> {
    let Some(watch) = watch else {
        return future::pending().await;
    };
    let events = watch.events.events().await?;
    Ok(events.iter().any(|event| watch.concerns(event)))
}
