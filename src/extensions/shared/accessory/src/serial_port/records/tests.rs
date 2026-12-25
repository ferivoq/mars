use super::*;

const SERIAL_PORT_ON_5: [u8; 29] = [
    0x35, 0x1b, 0x35, 0x19, 0x09, 0x00, 0x01, 0x35, 0x03, 0x19, 0x11, 0x01, 0x09, 0x00, 0x04, 0x35,
    0x0c, 0x35, 0x03, 0x19, 0x01, 0x00, 0x35, 0x05, 0x19, 0x00, 0x03, 0x08, 0x05,
];
const SEQUENCE_OF_A_BYTE_COUNT: u8 = 0x35;
const SEQUENCE_OF_A_WIDE_COUNT: u8 = 0x36;
const ALTERNATIVE_OF_A_BYTE_COUNT: u8 = 0x3d;
const UUID_OF_2_BYTES: u8 = 0x19;
const UUID_OF_4_BYTES: u8 = 0x1a;
const UUID_OF_16_BYTES: u8 = 0x1c;
const UNSIGNED_OF_1_BYTE: u8 = 0x08;
const UNSIGNED_OF_2_BYTES: u8 = 0x09;
const L2CAP: u16 = 0x0100;
const CLASSES: u16 = 0x0001;
const PROTOCOL_LIST: u16 = 0x0004;
const SERIAL_PORT_CLASS: u16 = 0x1101;
const RFCOMM_PROTOCOL: u16 = 0x0003;
const VENDOR_CLASS: [u8; 17] = [
    0x1c, 0x0c, 0xf1, 0x2d, 0x31, 0xfa, 0xc3, 0x45, 0x53, 0xbd, 0x80, 0xd6, 0x83, 0x2e, 0x7b, 0x39,
    0x47,
];
const NESTED_TOO_DEEP: usize = 64;

fn tagged(header: u8, body: &[u8]) -> Vec<u8> {
    let mut element = vec![header];
    element.extend_from_slice(body);
    element
}

fn held(header: u8, parts: &[Vec<u8>]) -> Vec<u8> {
    let body = parts.concat();
    let count = u8::try_from(body.len()).expect("a short body");
    tagged(header, &[vec![count], body].concat())
}

fn sequence(parts: &[Vec<u8>]) -> Vec<u8> {
    held(SEQUENCE_OF_A_BYTE_COUNT, parts)
}

fn wide_sequence(parts: &[Vec<u8>]) -> Vec<u8> {
    let body = parts.concat();
    let count = u16::try_from(body.len()).expect("a short body");
    let count = count.to_be_bytes().to_vec();
    tagged(SEQUENCE_OF_A_WIDE_COUNT, &[count, body].concat())
}

fn short_uuid(uuid: u16) -> Vec<u8> {
    tagged(UUID_OF_2_BYTES, &uuid.to_be_bytes())
}

fn full_uuid(short: u16) -> Vec<u8> {
    let [high, low] = short.to_be_bytes();
    let start = [UUID_OF_16_BYTES, 0, 0, high, low];
    [start.as_slice(), BASE_UUID_END.as_slice()].concat()
}

fn attribute(id: u16) -> Vec<u8> {
    tagged(UNSIGNED_OF_2_BYTES, &id.to_be_bytes())
}

fn on_channel(rfcomm: Vec<u8>, channel: u8) -> Vec<u8> {
    let over = sequence(&[short_uuid(L2CAP)]);
    let channel = vec![UNSIGNED_OF_1_BYTE, channel];
    sequence(&[over, sequence(&[rfcomm, channel])])
}

fn record_of(class: Vec<u8>, protocols: Vec<u8>) -> Vec<u8> {
    let classes = sequence(&[class]);
    let attributes = [attribute(CLASSES), classes, attribute(PROTOCOL_LIST)];
    sequence(&[attributes.concat(), protocols])
}

fn serial_port_on(channel: u8) -> Vec<u8> {
    let protocols = on_channel(short_uuid(RFCOMM_PROTOCOL), channel);
    record_of(short_uuid(SERIAL_PORT_CLASS), protocols)
}

fn vendor_service_on(channel: u8) -> Vec<u8> {
    let protocols = on_channel(short_uuid(RFCOMM_PROTOCOL), channel);
    record_of(VENDOR_CLASS.to_vec(), protocols)
}

#[test]
fn the_channel_is_read_from_the_record_of_a_serial_port() {
    assert_eq!(serial_port_channel(&SERIAL_PORT_ON_5), Some(5));
    let built = sequence(&[serial_port_on(5)]);
    assert_eq!(built, SERIAL_PORT_ON_5);
}

#[test]
fn the_first_record_whose_class_is_the_serial_port_is_the_one_chosen() {
    let serial_ports = [serial_port_on(9), serial_port_on(14)].concat();
    let records = [vendor_service_on(2), serial_ports];
    assert_eq!(serial_port_channel(&sequence(&records)), Some(9));
}

#[test]
fn with_no_record_of_that_class_the_first_one_with_a_channel_is_chosen() {
    let only_l2cap = sequence(&[sequence(&[short_uuid(L2CAP)])]);
    let no_channel = record_of(short_uuid(SERIAL_PORT_CLASS), only_l2cap);
    let with_channels = [vendor_service_on(7), vendor_service_on(8)].concat();
    let records = [no_channel.clone(), with_channels];
    assert_eq!(serial_port_channel(&sequence(&records)), Some(7));
    assert_eq!(serial_port_channel(&sequence(&[no_channel])), None);
}

#[test]
fn no_record_at_all_gives_no_channel() {
    assert_eq!(serial_port_channel(&sequence(&[])), None);
    assert_eq!(serial_port_channel(&[]), None);
}

#[test]
fn a_uuid_of_any_width_names_the_class_and_the_protocol() {
    let wide_rfcomm = vec![UUID_OF_4_BYTES, 0x00, 0x00, 0x00, 0x03];
    let protocols = on_channel(wide_rfcomm, 11);
    let wide = record_of(full_uuid(SERIAL_PORT_CLASS), protocols);
    let records = [vendor_service_on(2), wide];
    assert_eq!(serial_port_channel(&sequence(&records)), Some(11));
    let protocols = on_channel(full_uuid(RFCOMM_PROTOCOL), 12);
    let full = record_of(short_uuid(SERIAL_PORT_CLASS), protocols);
    assert_eq!(serial_port_channel(&sequence(&[full])), Some(12));
    let protocols = on_channel(VENDOR_CLASS.to_vec(), 12);
    let not_rfcomm = record_of(short_uuid(SERIAL_PORT_CLASS), protocols);
    assert_eq!(serial_port_channel(&sequence(&[not_rfcomm])), None);
}

#[test]
fn the_channel_is_found_in_an_alternative_of_protocol_lists_and_under_a_wide_count() {
    let only_l2cap = sequence(&[sequence(&[short_uuid(L2CAP)])]);
    let with_rfcomm = on_channel(short_uuid(RFCOMM_PROTOCOL), 3);
    let either = held(ALTERNATIVE_OF_A_BYTE_COUNT, &[only_l2cap, with_rfcomm]);
    let either = record_of(short_uuid(SERIAL_PORT_CLASS), either);
    assert_eq!(serial_port_channel(&sequence(&[either])), Some(3));
    let wide = wide_sequence(&[serial_port_on(4)]);
    assert_eq!(serial_port_channel(&wide), Some(4));
}

#[test]
fn a_channel_rfcomm_does_not_have_is_no_channel() {
    for channel in [0, 31, 255] {
        let lists = sequence(&[serial_port_on(channel)]);
        assert_eq!(serial_port_channel(&lists), None, "{channel}");
    }
    let wide_channel = vec![UNSIGNED_OF_2_BYTES, 0x01, 0x05];
    let rfcomm = sequence(&[short_uuid(RFCOMM_PROTOCOL), wide_channel]);
    let wide = record_of(short_uuid(SERIAL_PORT_CLASS), sequence(&[rfcomm]));
    assert_eq!(serial_port_channel(&sequence(&[wide])), None);
}

#[test]
fn an_answer_cut_short_anywhere_gives_no_channel_and_never_panics() {
    for kept in 0..SERIAL_PORT_ON_5.len() {
        let cut = &SERIAL_PORT_ON_5[..kept];
        assert_eq!(serial_port_channel(cut), None, "{kept} bytes kept");
    }
}

#[test]
fn an_answer_with_any_byte_changed_never_panics() {
    for at in 0..SERIAL_PORT_ON_5.len() {
        for byte in 0..=u8::MAX {
            let mut changed = SERIAL_PORT_ON_5;
            changed[at] = byte;
            let channel = serial_port_channel(&changed);
            let allowed = FIRST_CHANNEL..=LAST_CHANNEL;
            assert!(channel.is_none_or(|channel| allowed.contains(&channel)));
        }
    }
}

#[test]
fn counts_that_run_past_the_end_give_no_channel() {
    let past_the_end: [&[u8]; 6] = [
        &[0x35],
        &[0x35, 0x05, 0x35],
        &[0x36, 0xff],
        &[0x36, 0xff, 0xff, 0x35],
        &[0x37, 0xff, 0xff, 0xff],
        &[0x37, 0xff, 0xff, 0xff, 0xff, 0x35, 0x00],
    ];
    for bytes in past_the_end {
        assert_eq!(serial_port_channel(bytes), None, "{bytes:02x?}");
    }
}

#[test]
fn protocol_lists_nested_deeper_than_any_real_one_are_not_followed() {
    let channel = vec![UNSIGNED_OF_1_BYTE, 5];
    let mut nested = sequence(&[short_uuid(RFCOMM_PROTOCOL), channel]);
    for _ in 0..NESTED_AT_MOST {
        nested = sequence(&[nested]);
    }
    let followed = record_of(short_uuid(SERIAL_PORT_CLASS), nested.clone());
    assert_eq!(serial_port_channel(&sequence(&[followed])), Some(5));
    let deeper = sequence(&[nested]);
    let too_deep = record_of(short_uuid(SERIAL_PORT_CLASS), deeper);
    assert_eq!(serial_port_channel(&sequence(&[too_deep])), None);
}

#[test]
fn a_protocol_list_that_only_nests_gives_no_channel() {
    let mut bottomless = sequence(&[]);
    for _ in 0..NESTED_TOO_DEEP {
        bottomless = wide_sequence(&[bottomless]);
    }
    let classes = sequence(&[short_uuid(SERIAL_PORT_CLASS)]);
    let attributes = [attribute(CLASSES), classes, attribute(PROTOCOL_LIST)];
    let only_nests = wide_sequence(&[attributes.concat(), bottomless]);
    assert_eq!(serial_port_channel(&wide_sequence(&[only_nests])), None);
}
