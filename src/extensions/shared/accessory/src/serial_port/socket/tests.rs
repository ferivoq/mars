use std::os::unix::net::UnixStream;

use super::*;

const DEVICE: &str = "AA:BB:CC:0D:EE:01";
const BLUETOOTH: u16 = 31;
const SERVICE_DISCOVERY: u16 = 1;
const L2CAP_ADDRESS_BYTES: u32 = 14;
const RFCOMM_ADDRESS_BYTES: u32 = 10;
const L2CAP_AFTER_THE_FAMILY: [u8; 12] = [
    0x01, 0x00, 0x01, 0xee, 0x0d, 0xcc, 0xbb, 0xaa, 0x00, 0x00, 0x00, 0x00,
];
const RFCOMM_AFTER_THE_FAMILY: [u8; 8] = [0x01, 0xee, 0x0d, 0xcc, 0xbb, 0xaa, 0x05, 0x00];

fn device() -> Address {
    Address::of_property(DEVICE).expect("an address")
}

#[test]
fn an_l2cap_address_is_laid_out_as_the_kernel_reads_it() {
    let bytes = Port::L2cap(SERVICE_DISCOVERY).address_bytes(device());
    assert_eq!(bytes[..FAMILY_BYTES], BLUETOOTH.to_ne_bytes());
    assert_eq!(bytes[FAMILY_BYTES..], L2CAP_AFTER_THE_FAMILY);
}

#[test]
fn an_rfcomm_address_is_laid_out_as_the_kernel_reads_it() {
    let bytes = Port::Rfcomm(5).address_bytes(device());
    assert_eq!(bytes[..FAMILY_BYTES], BLUETOOTH.to_ne_bytes());
    assert_eq!(bytes[FAMILY_BYTES..], RFCOMM_AFTER_THE_FAMILY);
}

#[test]
fn our_end_names_the_adapter_and_no_service_or_channel() {
    let ours = Port::L2cap(SERVICE_DISCOVERY).of_our_end();
    assert_eq!(ours.address_bytes(device())[2..4], [0x00, 0x00]);
    let ours = Port::Rfcomm(5).of_our_end();
    assert_eq!(ours.address_bytes(device())[8], 0x00);
}

#[test]
fn a_socket_address_keeps_its_family_and_its_length() {
    let l2cap = Port::L2cap(SERVICE_DISCOVERY).at(device());
    let l2cap = l2cap.expect("an address the kernel takes");
    assert_eq!(l2cap.address_family(), AddressFamily::BLUETOOTH);
    assert_eq!(l2cap.addr_len(), L2CAP_ADDRESS_BYTES);
    let rfcomm = Port::Rfcomm(5).at(device());
    let rfcomm = rfcomm.expect("an address the kernel takes");
    assert_eq!(rfcomm.address_family(), AddressFamily::BLUETOOTH);
    assert_eq!(rfcomm.addr_len(), RFCOMM_ADDRESS_BYTES);
}

#[test]
fn bytes_too_few_or_too_many_for_a_socket_address_are_refused() {
    assert!(socket_address(&[]).is_err());
    assert!(socket_address(&[0x1f]).is_err());
    let too_many = vec![0; size_of::<SocketAddrStorage>() + 1];
    assert!(socket_address(&too_many).is_err());
}

#[test]
fn each_port_opens_the_kind_of_socket_its_protocol_needs() {
    let l2cap = Port::L2cap(SERVICE_DISCOVERY);
    assert_eq!(l2cap.socket_type(), SocketType::SEQPACKET);
    assert_eq!(l2cap.protocol(), None);
    let rfcomm = Port::Rfcomm(5);
    assert_eq!(rfcomm.socket_type(), SocketType::STREAM);
    let number = rfcomm.protocol().map(|protocol| protocol.as_raw().get());
    assert_eq!(number, Some(RFCOMM_PROTOCOL));
}

#[test]
fn only_the_rfcomm_socket_asks_for_medium_security() {
    assert_eq!(Port::L2cap(SERVICE_DISCOVERY).security(), None);
    let asked = Port::Rfcomm(5).security().expect("a security level");
    assert_eq!((asked.level, asked.key_size), (2, 0));
    assert_eq!(size_of::<Security>(), 2);
}

#[test]
fn a_socket_that_takes_no_security_level_fails_with_the_kernels_error() {
    let (socket, _peer) = UnixStream::pair().expect("a socket pair");
    let security = Port::Rfcomm(5).security().expect("a security level");
    let refused = security.set_on(&OwnedFd::from(socket));
    let error = refused.expect_err("a Unix socket has no Bluetooth options");
    assert!(error.raw_os_error().is_some(), "{error}");
}
