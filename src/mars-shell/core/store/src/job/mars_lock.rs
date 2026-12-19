use std::fs::File;
use std::io;
use std::time::Duration;

use rustix::fs::FlockOperation;
use rustix::io::Errno;

pub(crate) const MARS_LOCK: &str = "/run/mars-store/lock";
pub(crate) const WAIT_CHECK_EVERY: Duration = Duration::from_millis(500);

pub(crate) fn opened() -> io::Result<File> {
    File::open(MARS_LOCK)
}

pub(crate) fn taken(lock: &File) -> Result<bool, Errno> {
    match rustix::fs::flock(lock, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(true),
        Err(Errno::AGAIN) => Ok(false),
        Err(error) => Err(error),
    }
}
