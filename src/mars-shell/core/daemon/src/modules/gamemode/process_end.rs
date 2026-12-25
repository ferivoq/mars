use std::io;
use std::os::fd::OwnedFd;

use rustix::process::Pid;
use rustix::process::PidfdFlags;
use tokio::io::Interest;
use tokio::io::unix::AsyncFd;

pub(super) struct ProcessEnd(AsyncFd<OwnedFd>);

impl ProcessEnd {
    pub(super) fn of(pid: u32) -> io::Result<ProcessEnd> {
        let pid = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let process = rustix::process::pidfd_open(pid, PidfdFlags::NONBLOCK)?;
        // SAFETY: the OwnedFd moves into the AsyncFd, which keeps it open while registered.
        let process = unsafe { AsyncFd::register_with_interest(process, Interest::READABLE) }?;
        Ok(ProcessEnd(process))
    }

    pub(super) async fn reached(&self) {
        if let Err(error) = self.0.readable().await {
            log::warn!("gamemode: watching the game's process: {error}");
        }
    }
}
