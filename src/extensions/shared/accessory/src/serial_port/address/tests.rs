use super::*;

const WRITTEN: [u8; BYTES] = [0xaa, 0xbb, 0xcc, 0x0d, 0xee, 0x01];

#[test]
fn an_address_is_read_from_the_property_in_either_case() {
    assert_eq!(
        Address::of_property("AA:BB:CC:0D:EE:01"),
        Some(Address(WRITTEN))
    );
    assert_eq!(
        Address::of_property("aa:bb:cc:0d:ee:01"),
        Some(Address(WRITTEN))
    );
}

#[test]
fn text_that_is_no_address_gives_none() {
    let not_addresses = [
        "",
        "AA:BB:CC:0D:EE",
        "AA:BB:CC:0D:EE:01:02",
        "AA:BB:CC:0D:EE:1",
        "AA:BB:CC:0D:EE:+1",
        "AA:BB:CC:0D:EE:GG",
        "AA_BB_CC_0D_EE_01",
        "AA:BB:CC:0D:EE:001",
        "/org/bluez/hci0/dev_AA_BB_CC_0D_EE_01",
    ];
    for text in not_addresses {
        assert_eq!(Address::of_property(text), None, "{text}");
    }
}

#[test]
fn a_socket_address_carries_the_last_written_byte_first() {
    let address = Address(WRITTEN);
    assert_eq!(
        address.last_byte_first(),
        [0x01, 0xee, 0x0d, 0xcc, 0xbb, 0xaa]
    );
}
