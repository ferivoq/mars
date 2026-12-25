use std::io;
use std::os::fd::OwnedFd;

use tokio::io::Interest;
use tokio::io::unix::AsyncFd;

pub struct Stream(AsyncFd<OwnedFd>);

impl Stream {
    pub(crate) fn new(socket: OwnedFd) -> io::Result<Stream> {
        rustix::io::ioctl_fionbio(&socket, true)?;
        // SAFETY: the AsyncFd owns the fd, so its number stays open until the AsyncFd drops.
        let registered = unsafe { AsyncFd::register(socket) };
        Ok(Stream(registered?))
    }

    #[must_use]
    pub(crate) fn registered(socket: AsyncFd<OwnedFd>) -> Stream {
        Stream(socket)
    }

    pub(crate) async fn read(&self, bytes: &mut [u8]) -> io::Result<usize> {
        self.0
            .async_io(Interest::READABLE, |socket| {
                rustix::io::read(socket, &mut *bytes).map_err(io::Error::from)
            })
            .await
    }

    pub(crate) async fn write_frame(&self, frame: &[u8]) -> io::Result<()> {
        let written = self
            .0
            .async_io(Interest::WRITABLE, |socket| {
                rustix::io::write(socket, frame).map_err(io::Error::from)
            })
            .await?;
        if written == frame.len() {
            Ok(())
        } else {
            Err(io::ErrorKind::WriteZero.into())
        }
    }
}
