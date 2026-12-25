use super::*;

fn assert_redacted(cases: &[(&str, &str)]) {
    for (written, expected) in cases {
        assert_eq!(no_names(written), *expected);
    }
}

#[test]
fn mac_addresses_are_hidden_however_they_are_written() {
    assert_redacted(&[
        ("wlan0 a4:5e:60:C1:0b:ff up", "wlan0 <mac> up"),
        ("A4-5E-60-C1-0B-FF", "<mac>"),
        (
            "nic-a4-5e-60-c1-0b-ff, Mars 2026-12-10-17-03-00-00",
            "nic-<mac>, Mars 2026-12-10-17-03-00-00",
        ),
        (
            "/org/bluez/hci0/dev_A4_5E_60_C1_0B_FF/fd1",
            "/org/bluez/hci0/dev_<mac>/fd1",
        ),
        (
            "bluez_output.A4_5E_60_C1_0B_FF.1 a4:5e:60:c1:0b:ff:",
            "bluez_output.<mac>.1 <mac>:",
        ),
        (
            "wlxa45e60c10bff: up, enxa45e60c10bff",
            "wlx<mac>: up, enx<mac>",
        ),
        (
            "12:34:56 a4:5e:60:c1:0b:ff:00",
            "12:34:56 a4:5e:60:c1:0b:ff:00",
        ),
        ("a4:5e-60:c1-0b:ff", "a4:5e-60:c1-0b:ff"),
        (
            "bssid:a4:5e:60:c1:0b:ff mac:a4:5e:60:c1:0b:ff:dead",
            "bssid:<mac> mac:<mac>:dead",
        ),
    ]);
}

#[test]
fn ip_addresses_are_hidden_and_versions_times_and_slots_are_not() {
    assert_redacted(&[
        (
            "from 192.168.1.20. to 10.0.0.1:53, not 1.2.3.4.5 or 300.1.1.1 or 6.12.1",
            "from <ip>. to <ip>:53, not 1.2.3.4.5 or 300.1.1.1 or 6.12.1",
        ),
        (
            "fe80::a65e:60ff:fec1:bff%wlan0 [2001:db8::1]:443 2001:db8:0:1:1:1:1:1/64",
            "<ip>%wlan0 [<ip>]:443 <ip>/64",
        ),
        (
            "address 2001:db8::20: unreachable",
            "address <ip>: unreachable",
        ),
        ("listening on ::1 and ::", "listening on ::1 and ::"),
        ("listening on ::1.", "listening on ::1."),
        (
            "from ::ffff:192.168.1.20 port 22, [::ffff:203.0.113.7]:443, 64:ff9b::192.0.2.1.",
            "from <ip> port 22, [<ip>]:443, <ip>.",
        ),
        (
            "addr:2001:db8::7 a::b::2 crate::ab::12",
            "addr:<ip> a::b::2 crate::ab::12",
        ),
        (
            "nouveau 0000:01:00.0 at 12:34:56 in std::fmt and abc::def",
            "nouveau 0000:01:00.0 at 12:34:56 in std::fmt and abc::def",
        ),
    ]);
}

#[test]
fn email_addresses_are_hidden_and_units_are_not() {
    assert_redacted(&[
        ("to bob.b+x@mail.example.org.", "to <email>."),
        (
            "Bob <bob@example.org>, zoë@example.org",
            "Bob <<email>>, <email>",
        ),
        (
            "user@1000.service getty@tty1.service app@autostart.service npm@1.2.3",
            "user@1000.service getty@tty1.service app@autostart.service npm@1.2.3",
        ),
        ("git@github", "git@github"),
    ]);
}

#[test]
fn ids_of_disks_and_machines_are_hidden() {
    assert_redacted(&[
        (
            "UUID=01234567-89ab-cdef-0123-456789abcdef GPU-01234567-89AB-cdef-0123-456789abcdef",
            "UUID=<id> GPU-<id>",
        ),
        (
            "/var/log/journal/0123456789abcdef0123456789abcdef/system.journal",
            "/var/log/journal/<id>/system.journal",
        ),
        (
            "commit 0123456789abcdef0123456789abcdef01234567 0x00000100",
            "commit 0123456789abcdef0123456789abcdef01234567 0x00000100",
        ),
        (
            "/dev/disk/by-id/nvme-Example_SSD_S5GXNX0T123456-part2: gone",
            "/dev/disk/by-id/<serial>: gone",
        ),
        (
            "dev-disk-by\\x2duuid-01234567\\x2d89ab\\x2dcdef\\x2d0123\\x2d456789abcdef.device: \
             timed out",
            "dev-disk-by\\x2duuid-<id>.device: timed out",
        ),
        (
            "dev-disk-by\\x2did-nvme\\x2dExample_S5GXNX0T.device timed out",
            "dev-disk-by\\x2did-<serial> timed out",
        ),
        (
            "/dev/disk/by-label/BACKUP dev-disk-by\\x2dlabel-BACKUP.device",
            "/dev/disk/by-label/<label> dev-disk-by\\x2dlabel-<label>",
        ),
    ]);
}

#[test]
fn serial_numbers_are_hidden_and_other_words_about_serial_are_not() {
    assert_redacted(&[
        ("SerialNumber: 123456", "SerialNumber: <serial>"),
        ("serial 99", "serial <serial>"),
        ("Serial Number=ABCDEF", "Serial Number=<serial>"),
        (
            "ID_SERIAL_SHORT=\"S5GX-12\"",
            "ID_SERIAL_SHORT=\"<serial>\"",
        ),
        ("serial no. X1Y2Z3, next", "serial no. <serial>, next"),
        ("serial8250: ttyS0", "serial8250: ttyS0"),
        ("the serial port failed", "the serial port failed"),
    ]);
    assert_eq!(alice().redact("nvme0 (s5gxnx0t123456)"), "nvme0 (<serial>)");
}
