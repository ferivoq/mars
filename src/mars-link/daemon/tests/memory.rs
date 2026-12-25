#![expect(clippy::unwrap_used, reason = "tests stop at the first surprise")]

use mars_link_proto::PairingCode;
use mars_link_proto::Session;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

#[expect(
    dead_code,
    reason = "the shared rig has more helpers than this test needs"
)]
mod common;

use common::Running;
use common::announce_and_be_dialled;
use common::identity_dialled_by;
use common::link_proxy;
use common::pair;
use common::wait_until_linked;

const MIB: usize = 1024 * 1024;
const ENDLESS_BYTES: usize = 96 * MIB;
const MOST_GROWTH_MIB: usize = 48;

fn peak_mib(running: &Running) -> usize {
    let status = std::fs::read_to_string(format!("/proc/{}/status", running.daemon.id())).unwrap();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap();
    line.split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<usize>()
        .unwrap()
        / 1024
}

async fn linked(test: &str) -> (Running, TcpStream, Session) {
    let (running, address) = common::spawn(
        &format!("mars-link-test-{test}-{}", std::process::id()),
        |daemon, state| {
            daemon.arg("--state").arg(state);
        },
    );
    let proxy = link_proxy(&address).await;
    let code: String = proxy.call("StartPairing", &()).await.unwrap();
    let laptop = code.parse::<PairingCode>().unwrap().laptop;
    let _: () = proxy.call("CancelPairing", &()).await.unwrap();
    let device = identity_dialled_by(&laptop);
    let (code, paired) = pair(&proxy, &device).await;
    let (stream, _, session) = announce_and_be_dialled(&device, &code, &paired).await;
    wait_until_linked(&proxy).await;
    (running, stream, session)
}

#[tokio::test(flavor = "current_thread")]
async fn a_message_that_never_ends_closes_the_link_and_not_the_laptops_memory() {
    let (running, mut stream, mut session) = linked("endless").await;
    let before = peak_mib(&running);
    let wire = session.sealer.seal(&vec![b'x'; ENDLESS_BYTES]);
    let without_the_last_record = &wire[..wire.len() - MIB];

    let sent = stream.write_all(without_the_last_record).await;

    let grown = peak_mib(&running) - before;
    println!("grew {grown} MiB, {sent:?}");
    assert!(sent.is_err(), "the laptop kept listening");
    assert!(grown < MOST_GROWTH_MIB, "the laptop grew by {grown} MiB");
}
