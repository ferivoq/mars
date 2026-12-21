use std::io::Read;
use std::io::Write;
use std::os::unix::net::UnixStream;

use serde_json::Value;
use serde_json::json;

use super::*;
use crate::about::Detail;
use crate::buds::Control;
use crate::captures::BUDS4_PRO_EXTENDED_STATUS;
use crate::frame::Frames;

const BUDS4_PRO: u16 = 0x0167;
const READ_BYTES: usize = 64;

fn ready_buds() -> Buds {
    let mut frames = Frames::default();
    frames.received(BUDS4_PRO_EXTENDED_STATUS);
    let frame = frames.next().expect("a whole frame");
    let mut buds = Buds::connecting(Model::known(Some(BUDS4_PRO), ""));
    buds.received(&frame);
    buds
}

fn linked_over(socket: UnixStream) -> Device {
    let stream = Stream::new(OwnedFd::from(socket)).expect("a socket the runtime can watch");
    Device {
        attempt: None,
        product: String::new(),
        buds: ready_buds(),
        stream: Some(Arc::new(stream)),
        tasks: JoinSet::new(),
    }
}

fn written_to(earbuds: &mut UnixStream) -> Vec<u8> {
    let mut read = [0; READ_BYTES];
    let count = earbuds.read(&mut read).expect("a frame to read");
    read[..count].to_vec()
}

fn framed(request: Request) -> Vec<u8> {
    request.frame().expect("a request that may be sent")
}

fn ambient_sound(device: &Device) -> Request {
    let asked = device.buds.set_request(Control::Noise, &json!("ambient"));
    asked.expect("a set it takes")
}

#[tokio::test]
async fn a_request_whose_frame_is_written_is_done_and_holds_what_it_asked() {
    let (ours, mut earbuds) = UnixStream::pair().expect("a socket pair");
    earbuds
        .set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    assert_eq!(device.buds.view()["noise"]["mode"], "anc");
    let request = ambient_sound(&device);
    assert!(device.send(request).await.is_ok());
    assert_eq!(device.buds.view()["noise"]["mode"], "ambient");
    assert_eq!(written_to(&mut earbuds), framed(request));
    assert!(device.send(Request::RingStart).await.is_ok());
    assert_eq!(device.buds.view()["ringing"], true);
    assert_eq!(written_to(&mut earbuds), framed(Request::RingStart));
}

#[tokio::test(start_paused = true)]
async fn a_request_the_socket_has_no_room_for_fails_holds_nothing_and_keeps_the_link() {
    let (mut ours, _earbuds) = UnixStream::pair().expect("a socket pair");
    ours.set_nonblocking(true)
        .expect("a socket that never blocks");
    while ours.write(&[0; READ_BYTES]).is_ok_and(|taken| taken > 0) {}
    let mut device = linked_over(ours);
    let request = ambient_sound(&device);
    let sent = device.send(request).await;
    assert!(matches!(sent, Err(NotSent::TookNothing)), "{sent:?}");
    let sent = device.send(Request::RingStart).await;
    assert!(matches!(sent, Err(NotSent::TookNothing)), "{sent:?}");
    let view = device.buds.view();
    assert_eq!(view["link"], "ready");
    assert_eq!(view["noise"]["mode"], "anc");
    assert_eq!(view["ringing"], false);
}

#[tokio::test]
async fn a_request_whose_write_breaks_fails_and_ends_the_link() {
    let (ours, earbuds) = UnixStream::pair().expect("a socket pair");
    let mut device = linked_over(ours);
    let request = ambient_sound(&device);
    drop(earbuds);
    let sent = device.send(request).await;
    assert!(matches!(sent, Err(NotSent::StreamBroke(_))), "{sent:?}");
    let view = device.buds.view();
    assert_eq!(view["link"], "connecting");
    assert_eq!(view["noise"]["mode"], Value::Null);
    let sent = device.send(request).await;
    assert!(matches!(sent, Err(NotSent::NoLink)), "{sent:?}");
}

#[tokio::test]
async fn the_three_details_are_asked_once_each_with_an_empty_request() {
    let (ours, mut earbuds) = UnixStream::pair().expect("a socket pair");
    earbuds
        .set_nonblocking(true)
        .expect("a socket that never blocks");
    let mut device = linked_over(ours);
    assert!(device.ask_details().await.is_ok());
    let asked = Detail::ALL.iter().copied().map(Request::Ask);
    let frames: Vec<u8> = asked.flat_map(framed).collect();
    assert_eq!(written_to(&mut earbuds), frames);
    assert!(device.buds.details_to_ask().is_empty());
    assert!(device.ask_details().await.is_ok());
    let mut read = [0; READ_BYTES];
    let nothing_more = earbuds.read(&mut read);
    assert!(nothing_more.is_err(), "{nothing_more:?}");
}

#[tokio::test(start_paused = true)]
async fn details_the_socket_has_no_room_for_are_given_up_after_one_wait() {
    let (mut ours, _earbuds) = UnixStream::pair().expect("a socket pair");
    ours.set_nonblocking(true)
        .expect("a socket that never blocks");
    while ours.write(&[0; READ_BYTES]).is_ok_and(|taken| taken > 0) {}
    let mut device = linked_over(ours);
    let began = Instant::now();
    let asked = device.ask_details().await;
    assert!(matches!(asked, Err(NotSent::TookNothing)), "{asked:?}");
    assert!(device.buds.details_to_ask().is_empty());
    assert!(device.ask_details().await.is_ok());
    assert!(began.elapsed() < WRITE_WITHIN * 2, "{:?}", began.elapsed());
    assert_eq!(device.buds.view()["link"], "ready");
}
