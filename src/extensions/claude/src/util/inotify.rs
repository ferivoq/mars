use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::inotify;
use rustix::fs::inotify::CreateFlags;
use tokio::io::unix::AsyncFd;

pub(crate) use rustix::fs::inotify::WatchFlags as Watch;

use super::fd::readable_fd;

const EVENT_BUFFER_BYTES: usize = 8192;

pub(crate) struct Event {
    pub(crate) wd: i32,
}

pub(crate) struct Inotify {
    fd: AsyncFd<OwnedFd>,
}

impl Inotify {
    pub(crate) fn new() -> io::Result<Inotify> {
        let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        Ok(Inotify {
            fd: readable_fd(fd)?,
        })
    }

    pub(crate) fn add(&self, path: &Path, mask: Watch) -> io::Result<i32> {
        Ok(inotify::add_watch(self.fd.get_ref(), path, mask)?)
    }

    pub(crate) fn remove(&self, wd: i32) {
        if let Err(error) = inotify::remove_watch(self.fd.get_ref(), wd) {
            log::debug!("inotify watch {wd} was gone already: {error}");
        }
    }

    pub(crate) async fn events(&self) -> io::Result<Vec<Event>> {
        let mut buf = [MaybeUninit::<u8>::uninit(); EVENT_BUFFER_BYTES];
        loop {
            let mut guard = self.fd.readable().await?;
            let mut out = Vec::new();
            let mut reader = inotify::Reader::new(self.fd.get_ref(), &mut buf);
            loop {
                match reader.next() {
                    Ok(event) => out.push(Event { wd: event.wd() }),
                    Err(rustix::io::Errno::AGAIN) => break,
                    Err(error) => return Err(error.into()),
                }
            }
            guard.clear_ready();
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }
}

#[must_use]
pub(crate) fn dir_changes() -> Watch {
    Watch::CREATE | Watch::DELETE | Watch::MOVED_FROM | Watch::MOVED_TO | Watch::CLOSE_WRITE
}
