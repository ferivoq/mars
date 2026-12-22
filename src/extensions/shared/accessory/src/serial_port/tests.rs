use std::io::ErrorKind;

use super::*;

#[test]
fn the_serial_port_service_is_told_whatever_its_case() {
    assert!(is_the_service(SERIAL_PORT_SERVICE));
    assert!(is_the_service(&SERIAL_PORT_SERVICE.to_ascii_uppercase()));
    assert!(!is_the_service("00001102-0000-1000-8000-00805f9b34fb"));
    assert!(!is_the_service("1101"));
}

#[test]
fn a_serial_port_that_did_not_open_says_why_in_plain_words() {
    let refused = SerialPortError::NotConnected {
        channel: 5,
        error: ErrorKind::ConnectionRefused.into(),
    };
    let said = refused.to_string();
    let start = "connecting to the accessory's serial port on channel 5: ";
    assert!(said.starts_with(start), "{said}");
    let said = SerialPortError::from(Unusable::NoSerialPort).to_string();
    let whole = "the accessory's answer about its serial port lists no serial port";
    assert_eq!(said, whole);
    assert_eq!(SerialPortError::lists_no_serial_port().to_string(), whole);
    let late = SerialPortError::NotInTime(Duration::from_secs(30));
    let whole = "the accessory's serial port did not open within 30 s";
    assert_eq!(late.to_string(), whole);
}

#[test]
fn a_serial_port_is_opened_only_while_the_accessory_is_connected() {
    assert!(only_while_connected(true).is_ok());
    let gone = only_while_connected(false).expect_err("no serial port to open");
    assert!(matches!(gone, SerialPortError::NotConnectedToUs));
    assert_eq!(gone.to_string(), "the accessory is not connected");
}
