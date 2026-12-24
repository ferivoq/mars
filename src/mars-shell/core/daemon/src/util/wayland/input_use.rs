use std::convert::Infallible;
use std::future;
use std::io;
use std::io::ErrorKind;
use std::mem;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task;
use tokio::task::JoinHandle;
use tokio::time;

use super::Connection;
use super::Interface;

const FOLLOW_AGAIN_AFTER: Duration = Duration::from_secs(5);
const ASK_AGAIN_AFTER: Duration = Duration::from_mins(5);

const SEAT_INTERFACE: Interface = Interface {
    name: "wl_seat",
    version: 1,
};
const IDLE_NOTIFIER_INTERFACE: Interface = Interface {
    name: "ext_idle_notifier_v1",
    version: 2,
};

const SEAT: u32 = super::FIRST_FREE_OBJECT;
const IDLE_NOTIFIER: u32 = SEAT + 1;
const NOTIFICATION: u32 = SEAT + 2;

const GET_IDLE_NOTIFICATION: u16 = 1;
const GET_INPUT_IDLE_NOTIFICATION: u16 = 2;

const NOTIFICATION_IDLED: u16 = 0;
const NOTIFICATION_RESUMED: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputUse {
    InUse,
    Resting,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heeding {
    Inhibitors,
    InputAlone,
}

impl Heeding {
    fn request(self) -> u16 {
        match self {
            Heeding::Inhibitors => GET_IDLE_NOTIFICATION,
            Heeding::InputAlone => GET_INPUT_IDLE_NOTIFICATION,
        }
    }
}

pub struct InputUseWatch {
    news: watch::Receiver<InputUse>,
    task: JoinHandle<()>,
}

impl InputUseWatch {
    #[must_use]
    pub fn start(rests_after: Duration, heeding: Heeding) -> InputUseWatch {
        let (tell, news) = watch::channel(InputUse::Unknown);
        InputUseWatch {
            news,
            task: task::spawn(follow(tell, rests_after, heeding)),
        }
    }

    pub async fn changed(&mut self) -> InputUse {
        if self.news.changed().await.is_err() {
            return future::pending().await;
        }
        *self.news.borrow_and_update()
    }
}

impl Drop for InputUseWatch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn follow(tell: watch::Sender<InputUse>, rests_after: Duration, heeding: Heeding) {
    loop {
        let Err(error) = follow_compositor(&tell, rests_after, heeding).await;
        change(&tell, InputUse::Unknown);
        if super::socket().is_none() {
            log::info!("no Wayland display: input isn't followed");
            return;
        }
        log::warn!("the compositor's input idle signal: {error}");
        time::sleep(if error.kind() == ErrorKind::Unsupported {
            ASK_AGAIN_AFTER
        } else {
            FOLLOW_AGAIN_AFTER
        })
        .await;
    }
}

async fn follow_compositor(
    tell: &watch::Sender<InputUse>,
    rests_after: Duration,
    heeding: Heeding,
) -> io::Result<Infallible> {
    let mut connection = Connection::open().await?;
    connection.bind(SEAT_INTERFACE, SEAT).await?;
    connection
        .bind(IDLE_NOTIFIER_INTERFACE, IDLE_NOTIFIER)
        .await?;
    let timeout_ms =
        u32::try_from(rests_after.as_millis()).expect("a rest is minutes long at most");
    connection
        .request(
            IDLE_NOTIFIER,
            heeding.request(),
            &[NOTIFICATION, timeout_ms, SEAT],
        )
        .await?;
    change(tell, InputUse::InUse);
    loop {
        let event = connection.next_event().await?;
        match (event.object, event.opcode) {
            (NOTIFICATION, NOTIFICATION_IDLED) => change(tell, InputUse::Resting),
            (NOTIFICATION, NOTIFICATION_RESUMED) => change(tell, InputUse::InUse),
            _ => {}
        }
    }
}

fn change(tell: &watch::Sender<InputUse>, now: InputUse) {
    tell.send_if_modified(|last| mem::replace(last, now) != now);
}
