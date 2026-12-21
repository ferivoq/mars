use std::ffi::c_int;
use std::ffi::c_void;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::os::fd::OwnedFd;
use std::ptr;

use libc::SOL_BLUETOOTH;
use libc::socklen_t;
use rustix::io::Errno;
use rustix::net;
use rustix::net::AddressFamily;
use rustix::net::Protocol;
use rustix::net::RawProtocol;
use rustix::net::SocketAddrAny;
use rustix::net::SocketFlags;
use rustix::net::SocketType;
use rustix::net::addr::SocketAddrLen;
use rustix::net::addr::SocketAddrStorage;
use rustix::net::sockopt;
use tokio::io::unix::AsyncFd;

use super::address::Address;

const L2CAP_PROTOCOL: u32 = 0;
const RFCOMM_PROTOCOL: u32 = 3;
const NO_SERVICE: u16 = 0;
const NO_CHANNEL: u8 = 0;
const FAMILY_BYTES: usize = 2;
const NO_CHANNEL_ID: [u8; 2] = [0, 0];
const CLASSIC_ADDRESS: u8 = 0;
const PADDING: u8 = 0;
const SECURITY_OPTION: c_int = 4;
const MEDIUM_SECURITY: u8 = 2;
const ANY_KEY_SIZE: u8 = 0;

#[derive(Clone, Copy)]
pub(super) enum Port {
    L2cap(u16),
    Rfcomm(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
struct Security {
    level: u8,
    key_size: u8,
}

impl Security {
    fn set_on(self, socket: &OwnedFd) -> io::Result<()> {
        let socket = socket.as_raw_fd();
        let value = ptr::from_ref(&self).cast::<c_void>();
        let length = socklen_t::try_from(size_of::<Security>()).map_err(io::Error::other)?;
        // SAFETY: the caller keeps the fd open; the kernel only reads `length` live bytes.
        let set =
            unsafe { libc::setsockopt(socket, SOL_BLUETOOTH, SECURITY_OPTION, value, length) };
        if set == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

impl Port {
    fn socket_type(self) -> SocketType {
        match self {
            Port::L2cap(_) => SocketType::SEQPACKET,
            Port::Rfcomm(_) => SocketType::STREAM,
        }
    }

    fn protocol(self) -> Option<Protocol> {
        let number = match self {
            Port::L2cap(_) => L2CAP_PROTOCOL,
            Port::Rfcomm(_) => RFCOMM_PROTOCOL,
        };
        RawProtocol::new(number).map(Protocol::from_raw)
    }

    fn security(self) -> Option<Security> {
        match self {
            Port::L2cap(_) => None,
            Port::Rfcomm(_) => Some(Security {
                level: MEDIUM_SECURITY,
                key_size: ANY_KEY_SIZE,
            }),
        }
    }

    fn of_our_end(self) -> Port {
        match self {
            Port::L2cap(_) => Port::L2cap(NO_SERVICE),
            Port::Rfcomm(_) => Port::Rfcomm(NO_CHANNEL),
        }
    }

    fn address_bytes(self, address: Address) -> Vec<u8> {
        let family = AddressFamily::BLUETOOTH.as_raw();
        let address = address.last_byte_first();
        let mut bytes = family.to_ne_bytes().to_vec();
        match self {
            Port::L2cap(service) => {
                bytes.extend(service.to_le_bytes());
                bytes.extend(address);
                bytes.extend(NO_CHANNEL_ID);
                bytes.extend([CLASSIC_ADDRESS, PADDING]);
            }
            Port::Rfcomm(channel) => {
                bytes.extend(address);
                bytes.extend([channel, PADDING]);
            }
        }
        bytes
    }

    fn at(self, address: Address) -> io::Result<SocketAddrAny> {
        socket_address(&self.address_bytes(address))
    }
}

fn socket_address(bytes: &[u8]) -> io::Result<SocketAddrAny> {
    let lengths = FAMILY_BYTES..=size_of::<SocketAddrStorage>();
    let length = SocketAddrLen::try_from(bytes.len()).ok();
    let length = length.filter(|_| lengths.contains(&bytes.len()));
    let length = length.ok_or(io::ErrorKind::InvalidInput)?;
    let mut storage = MaybeUninit::<SocketAddrStorage>::zeroed();
    let filled = storage.as_mut_ptr().cast::<u8>();
    // SAFETY: the storage holds at least `bytes.len()` (checked above) and is a new local.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), filled, bytes.len()) };
    // SAFETY: zeroed, then filled with a socket address of `length` that starts with its family.
    let address = unsafe { SocketAddrAny::new(storage, length) };
    Ok(address)
}

pub(super) async fn connected(
    adapter: Address,
    device: Address,
    port: Port,
) -> io::Result<AsyncFd<OwnedFd>> {
    let flags = SocketFlags::NONBLOCK | SocketFlags::CLOEXEC;
    let bluetooth = AddressFamily::BLUETOOTH;
    let socket = net::socket_with(bluetooth, port.socket_type(), flags, port.protocol())?;
    if let Some(security) = port.security() {
        security.set_on(&socket)?;
    }
    net::bind(&socket, &port.of_our_end().at(adapter)?)?;
    let begun = net::connect(&socket, &port.at(device)?);
    // SAFETY: the AsyncFd owns the fd, which stays open until it drops or gives the fd back.
    let socket = unsafe { AsyncFd::register(socket) }?;
    if let Err(error) = begun {
        if error != Errno::INPROGRESS {
            return Err(error.into());
        }
        socket.writable().await?.retain_ready();
        sockopt::socket_error(&socket)??;
    }
    Ok(socket)
}

#[cfg(test)]
mod tests;
