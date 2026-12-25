use super::*;
use crate::SERIAL_PORT_SERVICE;
use crate::Socket;
use crate::test_accessory::Lines;

fn serial_port_rig() -> (Rig, PeerSocket) {
    let bluez = FakeBluez::with_uuids(vec![SERIAL_PORT_SERVICE.to_string()]);
    let (socket, peer) = PeerSocket::pair().expect("a socket pair");
    bluez.serial_port_will_open(OwnedFd::from(socket));
    (rig_over(bluez), peer)
}

async fn serial_port_tried(rig: &mut Rig) -> LinkEvent<Socket<Lines>> {
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.services_read().await;
    let tried = rig.watcher.link_events.recv().await;
    tried.expect("what became of the serial port")
}

#[tokio::test]
async fn a_serial_port_accessory_is_followed_over_its_own_socket_and_asks_bluez_for_no_profile() {
    let (mut rig, mut peer) = serial_port_rig();
    let opened = serial_port_tried(&mut rig).await;
    assert!(matches!(opened, LinkEvent::Opened { .. }));
    rig.watcher.link_changed(opened).await;
    assert_eq!(written_to(&mut peer), b"hello\n");
    assert!(rig.watcher.devices[DEVICE].is_followed());
    assert_eq!(rig.bluez.asked(), ["UUIDs", "OpenSerialPort"]);
    peer.write_all(b"level 5\n").expect("a line to the watcher");
    let heard = rig.watcher.link_events.recv().await;
    let heard = heard.expect("what the socket heard");
    rig.watcher.link_changed(heard).await;
    assert_eq!(view_of(&rig)["link"], "ready");
}

#[tokio::test]
async fn a_serial_port_opened_for_an_attempt_the_row_has_left_behind_is_closed_unfollowed() {
    let (mut rig, mut peer) = serial_port_rig();
    let opened = serial_port_tried(&mut rig).await;
    rig.watcher.rows_changed(&json!([])).await;
    rig.watcher.rows_changed(&connected_accessory()).await;
    rig.watcher.link_changed(opened).await;
    assert!(!rig.watcher.devices[DEVICE].is_followed());
    assert_eq!(view_of(&rig)["link"], "connecting");
    peer.set_read_timeout(Some(Duration::from_secs(1)))
        .expect("a read that gives up");
    assert_eq!(peer.read(&mut [0; READ_BYTES]).ok(), Some(0));
}

#[tokio::test(start_paused = true)]
async fn a_serial_port_that_does_not_open_is_tried_again_while_the_row_stays() {
    let bluez = FakeBluez::with_uuids(vec![SERIAL_PORT_SERVICE.to_string()]);
    let mut rig = rig_over(bluez);
    let not_opened = serial_port_tried(&mut rig).await;
    assert!(matches!(not_opened, LinkEvent::NotOpened { .. }));
    rig.watcher.link_changed(not_opened).await;
    assert_eq!(view_of(&rig)["link"], "connecting");
    let retry_at = rig.watcher.devices[DEVICE].accessory.next_deadline();
    let retry_at = retry_at.expect("a retry to wait for");
    rig.watcher.deadline_passed(retry_at).await;
    rig.services_read().await;
    assert_eq!(
        rig.bluez.asked(),
        ["UUIDs", "OpenSerialPort", "UUIDs", "OpenSerialPort"]
    );
}

#[tokio::test]
async fn core_hanging_up_drops_a_serial_port_link_and_asks_bluez_to_disconnect_no_profile() {
    let (mut rig, _peer) = serial_port_rig();
    let opened = serial_port_tried(&mut rig).await;
    rig.watcher.link_changed(opened).await;
    assert!(rig.watcher.devices[DEVICE].accessory.wants_a_link());
    drop(rig.core);
    let ended = time::timeout(RUN_ENDS_WITHIN, rig.watcher.run(rig.events)).await;
    assert!(ended.expect("a run that ends").is_ok());
    assert_eq!(
        rig.bluez.asked(),
        ["UUIDs", "OpenSerialPort", "UnregisterProfiles"]
    );
}
