use std::io::Read;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::mpsc;

use super::*;
use crate::Socket;
use crate::fake_bluez::FakeBluez;
use crate::rfcomm::Stream;
use crate::test_accessory::BURN_FRAME;
use crate::test_accessory::Line;
use crate::test_accessory::Lines;
use crate::test_accessory::Request;
use crate::test_accessory::TestAccessory;

const READ_BYTES: usize = 64;

fn ready_accessory() -> TestAccessory {
    let mut accessory = TestAccessory::of_product("");
    accessory.received(&Line::Level(5));
    accessory
}

fn linked_over(socket: UnixStream) -> Device<TestAccessory> {
    let stream = Stream::new(OwnedFd::from(socket)).expect("a socket the runtime can watch");
    Device {
        attempt: None,
        accessory: ready_accessory(),
        uuids: None,
        woken: None,
        open: Some(Arc::new(stream)),
        tasks: JoinSet::new(),
    }
}

fn written_to(peer: &mut UnixStream) -> Vec<u8> {
    let mut read = [0; READ_BYTES];
    let count = peer.read(&mut read).expect("a frame to read");
    read[..count].to_vec()
}

fn framed(request: Request) -> Vec<u8> {
    TestAccessory::framed(request).expect("a request that may be sent")
}

fn nothing_to_read(peer: &mut UnixStream) -> bool {
    let mut read = [0; READ_BYTES];
    peer.read(&mut read).is_err()
}

fn full(mut ours: UnixStream) -> UnixStream {
    ours.set_nonblocking(true)
        .expect("a socket that never blocks");
    while ours.write(&[0; READ_BYTES]).is_ok_and(|taken| taken > 0) {}
    ours
}

#[tokio::test]
async fn a_request_whose_frame_is_written_is_done_and_holds_what_it_asked() {
    let (ours, mut peer) = UnixStream::pair().expect("a socket pair");
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    assert_eq!(device.accessory.view()["volume"], Value::Null);
    assert!(
        device
            .send(&FakeBluez::default(), Request::SetVolume(3))
            .await
            .is_ok()
    );
    assert_eq!(device.accessory.view()["volume"], 3);
    assert_eq!(written_to(&mut peer), framed(Request::SetVolume(3)));
    assert!(
        device
            .send(&FakeBluez::default(), Request::RingStart)
            .await
            .is_ok()
    );
    assert_eq!(device.accessory.view()["ringing"], true);
    assert_eq!(written_to(&mut peer), framed(Request::RingStart));
}

#[tokio::test(start_paused = true)]
async fn a_request_the_socket_has_no_room_for_fails_holds_nothing_and_keeps_the_link() {
    let (ours, _peer) = UnixStream::pair().expect("a socket pair");
    let mut device = linked_over(full(ours));
    let sent = device
        .send(&FakeBluez::default(), Request::SetVolume(3))
        .await;
    assert!(matches!(sent, Err(NotSent::TookNothing(_))), "{sent:?}");
    let sent = device.send(&FakeBluez::default(), Request::RingStart).await;
    assert!(matches!(sent, Err(NotSent::TookNothing(_))), "{sent:?}");
    let view = device.accessory.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["volume"], Value::Null);
    assert_eq!(view["ringing"], false);
}

#[tokio::test]
async fn a_request_whose_write_breaks_fails_and_ends_the_link() {
    let (ours, peer) = UnixStream::pair().expect("a socket pair");
    let mut device = linked_over(ours);
    drop(peer);
    let sent = device
        .send(&FakeBluez::default(), Request::SetVolume(3))
        .await;
    assert!(matches!(sent, Err(NotSent::StreamBroke(_))), "{sent:?}");
    let view = device.accessory.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["level"], Value::Null);
    let sent = device
        .send(&FakeBluez::default(), Request::SetVolume(3))
        .await;
    assert!(matches!(sent, Err(NotSent::NoLink)), "{sent:?}");
}

#[tokio::test]
async fn a_frame_on_the_never_sent_list_is_not_written_and_the_link_stays() {
    let (ours, mut peer) = UnixStream::pair().expect("a socket pair");
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    assert_eq!(framed(Request::Burn), BURN_FRAME);
    let sent = device.send(&FakeBluez::default(), Request::Burn).await;
    assert!(matches!(sent, Err(NotSent::Forbidden(_))), "{sent:?}");
    assert!(nothing_to_read(&mut peer));
    assert_eq!(device.accessory.view()["link"], "ready");
}

#[tokio::test]
async fn a_request_the_accessory_cannot_frame_is_not_written_and_says_why() {
    let (ours, mut peer) = UnixStream::pair().expect("a socket pair");
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    let sent = device.send(&FakeBluez::default(), Request::Jam).await;
    let Err(NotSent::Forbidden(never_sent)) = sent else {
        panic!("a refusal while framing expected, got {sent:?}");
    };
    assert_eq!(never_sent.0, "no frame can carry a jam");
    assert!(nothing_to_read(&mut peer));
}

#[tokio::test]
async fn what_the_accessory_wants_asked_is_sent_once_with_no_verb_behind_it() {
    let (ours, mut peer) = UnixStream::pair().expect("a socket pair");
    peer.set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    assert!(device.ask(&FakeBluez::default()).await.is_ok());
    assert_eq!(written_to(&mut peer), framed(Request::Greet));
    assert!(device.accessory.to_ask().is_empty());
    assert!(device.ask(&FakeBluez::default()).await.is_ok());
    assert!(nothing_to_read(&mut peer));
}

#[tokio::test(start_paused = true)]
async fn what_the_socket_has_no_room_for_is_given_up_after_one_wait() {
    let (ours, _peer) = UnixStream::pair().expect("a socket pair");
    let mut device = linked_over(full(ours));
    let began = Instant::now();
    let asked = device.ask(&FakeBluez::default()).await;
    assert!(matches!(asked, Err(NotSent::TookNothing(_))), "{asked:?}");
    assert!(device.accessory.to_ask().is_empty());
    assert!(device.ask(&FakeBluez::default()).await.is_ok());
    assert!(
        began.elapsed() < crate::socket::WRITE_WITHIN * 2,
        "{:?}",
        began.elapsed()
    );
    assert_eq!(device.accessory.view()["link"], "ready");
}

#[tokio::test]
async fn a_followed_socket_reports_what_it_hears_then_that_it_closed() {
    let (events, mut heard) = mpsc::unbounded_channel::<LinkEvent<Socket<Lines>>>();
    let mut links = Links::new(FakeBluez::default(), events);
    let mut device = links.connect::<TestAccessory>("dev", "");
    let (ours, mut peer) = UnixStream::pair().expect("a socket pair");
    links
        .follow("dev", &mut device, OwnedFd::from(ours))
        .expect("a socket to follow");
    peer.write_all(b"level 4\nquiet\n")
        .expect("lines to the accessory's end");
    let mut said = Vec::new();
    while said.len() < 2 {
        match heard.recv().await {
            Some(LinkEvent::Heard { attempt, message }) => {
                assert!(device.is_on(&attempt));
                said.push(message);
            }
            Some(LinkEvent::ServicesRead { attempt, .. }) => assert!(device.is_on(&attempt)),
            _ => panic!("a line heard expected"),
        }
    }
    assert_eq!(said, [Line::Level(4), Line::Quiet]);
    drop(peer);
    let Some(LinkEvent::Closed { attempt }) = heard.recv().await else {
        panic!("the close expected");
    };
    assert!(device.is_on(&attempt));
}

#[tokio::test]
async fn a_followed_socket_makes_every_earlier_attempt_stale() {
    let (events, _heard) = mpsc::unbounded_channel::<LinkEvent<Socket<Lines>>>();
    let mut links = Links::new(FakeBluez::default(), events);
    let mut device = links.connect::<TestAccessory>("dev", "");
    let first = Attempt {
        device: "dev".to_string(),
        serial: 1,
    };
    assert!(device.is_on(&first));
    let (ours, _peer) = UnixStream::pair().expect("a socket pair");
    links
        .follow("dev", &mut device, OwnedFd::from(ours))
        .expect("a socket to follow");
    assert!(!device.is_on(&first));
    let second = Attempt { serial: 2, ..first };
    assert!(device.is_on(&second));
    device.end_link(Instant::now());
    assert!(!device.is_on(&second));
}
