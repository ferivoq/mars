use std::future::pending;
use std::time::Duration;

use tokio::time::Instant;

use crate::util::inotify::{Inotify, Watch};
use crate::util::sleep_until;
use crate::util::system_root;

const DEVICE_FOLDER: &str = "dev/input";
const SETTLE: Duration = Duration::from_secs(1);

pub(super) struct Hotplug {
    watch: Option<Inotify>,
    settled_at: Option<Instant>,
}

impl Hotplug {
    pub(super) fn watching() -> Hotplug {
        let folder = system_root().join(DEVICE_FOLDER);
        let watch = Inotify::new().and_then(|watch| {
            watch.add(&folder, Watch::CREATE | Watch::DELETE)?;
            Ok(watch)
        });
        Hotplug {
            watch: watch
                .inspect_err(|error| log::warn!("input: watching {}: {error}", folder.display()))
                .ok(),
            settled_at: None,
        }
    }

    pub(super) async fn changed(&mut self) {
        loop {
            let Some(watch) = &self.watch else {
                return pending().await;
            };
            tokio::select! {
                events = watch.events() => match events {
                    Ok(_) => self.settled_at = Some(Instant::now() + SETTLE),
                    Err(error) => {
                        log::warn!("input: watching for devices: {error}");
                        self.watch = None;
                    }
                },
                () = sleep_until(self.settled_at) => {
                    self.settled_at = None;
                    return;
                }
            }
        }
    }
}
