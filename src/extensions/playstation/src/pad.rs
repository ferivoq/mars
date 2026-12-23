use std::fs::File;
use std::fs::OpenOptions;
use std::io;
use std::io::Read;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use mars_ext::util::inotify::Inotify;
use mars_ext::util::inotify::Watch;
use mars_ext::util::send_if_listening;
use mars_ext_accessory::BluezError;
use mars_ext_accessory::BluezEvent;
use mars_ext_accessory::Boundary;
use mars_ext_accessory::Leaving;
use mars_ext_accessory::NotSetUp;
use mars_ext_accessory::Stack;
use mars_ext_accessory::Target;
use mars_ext_accessory::Transport;
use mars_ext_accessory::Unopened;
use mars_ext_accessory::Unwritten;
use rustix::event::PollFd;
use rustix::event::PollFlags;
use rustix::event::Timespec;
use rustix::fs::OFlags;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task;
use tokio::task::JoinSet;
use tokio::time;
use zbus::Connection;
use zbus::Proxy;

use super::look::Bus;
use super::look::Look;
use super::look::running;
use super::node;
use super::node::Node;
use super::roll;
use super::roll::Motors;
use super::sample::Sample;
use super::saved;
use super::settings::Settings;
use super::users;
use super::users::User;

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
const WRITE_WITHIN: Duration = Duration::from_secs(2);
const LOOKS_FOR_THE_NODE: u32 = 25;
const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(200);
const USERS_SETTLE_FOR: Duration = Duration::from_millis(700);
const REPORT_WITHIN: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 300_000_000,
};
const TRIES_TO_STOP: u32 = 3;
const REPORTS_HELD: usize = 64;
const REPORT_BYTES: usize = 128;

pub(super) struct Pad;

#[derive(Clone, Copy, Debug)]
pub(super) struct Models(pub &'static [&'static str]);

#[derive(Clone, Debug)]
pub(super) enum Heard {
    Present {
        bus: Bus,
        file: PathBuf,
        saved: Option<Settings>,
        user: Option<User>,
    },
    UsedBy(Option<User>),
    Felt(Option<Sample>),
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    Look(Look),
    Roll,
    Feel,
    TurnOff,
}

pub(super) struct Opened {
    pub device: String,
    pub node: File,
    pub bus: Bus,
    pub sequence: AtomicU8,
    pub rolls: AtomicU32,
    pub heard: UnboundedSender<Heard>,
    #[expect(dead_code, reason = "held so that dropping the link stops the task")]
    pub following: JoinSet<()>,
}

impl Opened {
    fn next_sequence(&self) -> u8 {
        self.sequence.fetch_add(1, Ordering::Relaxed) % 16
    }
}

pub(super) struct Handle {
    pub opened: Opened,
    pub hearing: UnboundedReceiver<Heard>,
}

impl Transport for Pad {
    type Named = Models;
    type Message = Heard;
    type Frame = Order;
    type Handle = Handle;
    type Open = Arc<Opened>;
    type Source = UnboundedReceiver<Heard>;
    type Bluez = Computer;

    const LINK_ENDS_WHEN_UNWANTED: bool = true;

    async fn bluez(
        _models: Models,
        _events: UnboundedSender<BluezEvent<Handle>>,
    ) -> Result<Computer, BluezError> {
        Ok(Computer {
            bus: Connection::system().await?,
            root: PathBuf::from("/"),
            saved: saved::folder(),
        })
    }

    fn follow(handle: Handle) -> io::Result<(Arc<Opened>, UnboundedReceiver<Heard>)> {
        Ok((Arc::new(handle.opened), handle.hearing))
    }

    async fn next(hearing: &mut UnboundedReceiver<Heard>) -> io::Result<Option<Heard>> {
        let heard = hearing.recv().await;
        Ok(heard.filter(|heard| !matches!(heard, Heard::Gone)))
    }
}

#[derive(Clone)]
pub(super) struct Computer {
    bus: Connection,
    root: PathBuf,
    saved: PathBuf,
}

impl Boundary<Pad> for Computer {
    type Stack = Computer;

    fn stack(self) -> Computer {
        self
    }
}

impl Stack<Pad> for Computer {
    async fn uuids(&self, _device: &str) -> Result<Vec<String>, BluezError> {
        Ok(Vec::new())
    }

    async fn open(&self, target: Target<'_, Models>) -> Result<Option<Handle>, Unopened> {
        let failed = |why: String| Unopened::Failed(why);
        let address = self.address_of(target.device).await.map_err(failed)?;
        let (node, file) = self.node_of(target.named, &address).await.map_err(failed)?;
        let watch = Inotify::new().and_then(|inotify| {
            let changes = Watch::OPEN | Watch::CLOSE_WRITE | Watch::CLOSE_NOWRITE | Watch::ATTRIB;
            inotify.add(&node.path, changes)?;
            Ok(inotify)
        });
        let watch = watch.map_err(|error| failed(format!("watching its device: {error}")))?;
        let kept = saved::file_of(&self.saved, &address);
        let processes = self.root.join("proc");
        let (path, keeps) = (node.path.clone(), kept.clone());
        let read =
            task::spawn_blocking(move || (users::user_of(&processes, &path), saved::read(&keeps)));
        let (user, saved) = read.await.map_err(|error| failed(error.to_string()))?;
        let (heard, hearing) = mpsc::unbounded_channel();
        send_if_listening(
            &heard,
            Heard::Present {
                bus: node.bus,
                file: kept,
                saved,
                user,
            },
        );
        let still = file
            .try_clone()
            .map_err(|error| failed(error.to_string()))?;
        let mut tasks = JoinSet::new();
        tasks.spawn(follow_users(FollowedNode {
            watch,
            node: node.path,
            file: still,
            processes: self.root.join("proc"),
            user,
            heard: heard.clone(),
        }));
        Ok(Some(Handle {
            opened: Opened {
                device: target.device.to_string(),
                node: file,
                bus: node.bus,
                sequence: AtomicU8::new(0),
                rolls: AtomicU32::new(0),
                heard,
                following: tasks,
            },
            hearing,
        }))
    }

    async fn write(&self, opened: &Arc<Opened>, order: &Order) -> Result<(), Unwritten> {
        match *order {
            Order::Look(look) => {
                let frame = look.framed(opened.bus, opened.next_sequence());
                let writing = Arc::clone(opened);
                let written = task::spawn_blocking(move || write_whole(&writing.node, &frame));
                match time::timeout(WRITE_WITHIN, written).await {
                    Ok(written) => Ok(written.map_err(io::Error::other)??),
                    Err(_) => Err(Unwritten::TookNothing(WRITE_WITHIN)),
                }
            }
            Order::Roll => {
                let rolling = Arc::clone(opened);
                let turn = opened.rolls.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
                task::spawn_blocking(move || {
                    if let Err(error) = roll_through(&rolling, turn) {
                        log::warn!("the roll after a vibration change: {error}");
                    }
                });
                Ok(())
            }
            Order::Feel => {
                let feeling = Arc::clone(opened);
                let felt = task::spawn_blocking(move || newest_report(&feeling.node));
                let report = felt.await.map_err(io::Error::other)??;
                let sample = Sample::read(opened.bus, &report);
                send_if_listening(&opened.heard, Heard::Felt(sample));
                Ok(())
            }
            Order::TurnOff => {
                let refused = |error: String| Unwritten::Refused(error);
                let device = self.device(&opened.device).await.map_err(refused)?;
                let asked = device.call::<_, _, ()>("Disconnect", &());
                match time::timeout(ANSWER_WITHIN, asked).await {
                    Ok(answered) => answered.map_err(|error| refused(error.to_string())),
                    Err(_) => Err(Unwritten::TookNothing(ANSWER_WITHIN)),
                }
            }
        }
    }

    async fn set_up(&self, _device: &str, _models: Models) -> Result<(), NotSetUp> {
        Ok(())
    }

    async fn let_go(&self, _target: Target<'_, Models>, _leaving: Leaving) {}

    async fn stop(&self) {}
}

impl Computer {
    async fn device(&self, device: &str) -> Result<Proxy<'static>, String> {
        let proxy = Proxy::new(&self.bus, BLUEZ, device.to_string(), DEVICE);
        proxy.await.map_err(|error| error.to_string())
    }

    async fn address_of(&self, device: &str) -> Result<String, String> {
        let device = self.device(device).await?;
        match time::timeout(ANSWER_WITHIN, device.get_property("Address")).await {
            Ok(address) => address.map_err(|error| error.to_string()),
            Err(_) => Err("BlueZ gave no answer".to_string()),
        }
    }

    async fn node_of(&self, models: Models, address: &str) -> Result<(Node, File), String> {
        let mut problem = "the computer has no input device for it".to_string();
        for _ in 0..LOOKS_FOR_THE_NODE {
            if let Some(node) = node::of_controller(&self.root, models.0, address) {
                match opened(&node.path) {
                    Ok(file) => return Ok((node, file)),
                    Err(error) => problem = format!("opening its input device: {error}"),
                }
            }
            time::sleep(LOOK_AGAIN_AFTER).await;
        }
        Err(problem)
    }
}

fn opened(node: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NONBLOCK.bits().cast_signed())
        .open(node)
}

fn write_whole(mut node: &File, frame: &[u8]) -> io::Result<()> {
    let written = node.write(frame)?;
    if written == frame.len() {
        Ok(())
    } else {
        Err(io::ErrorKind::WriteZero.into())
    }
}

fn roll_through(opened: &Opened, turn: u32) -> io::Result<()> {
    let run = |motors| {
        let frame = running(motors, opened.bus, opened.next_sequence());
        write_whole(&opened.node, &frame)
    };
    let started = Instant::now();
    let mut rolled = Ok(());
    while rolled.is_ok() && started.elapsed() < roll::LASTS {
        if opened.rolls.load(Ordering::Relaxed) != turn {
            return Ok(());
        }
        rolled = run(roll::at(started.elapsed()));
        thread::sleep(roll::STEP);
    }
    let mut stopped = run(Motors::default());
    for _ in 1..TRIES_TO_STOP {
        if stopped.is_ok() {
            break;
        }
        stopped = run(Motors::default());
    }
    rolled.and(stopped)
}

fn newest_report(mut node: &File) -> io::Result<Vec<u8>> {
    let mut report = [0; REPORT_BYTES];
    for _ in 0..REPORTS_HELD {
        match node.read(&mut report) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
            Err(error) => return Err(error),
        }
    }
    let mut waiting = [PollFd::new(&node, PollFlags::IN)];
    if rustix::event::poll(&mut waiting, Some(&REPORT_WITHIN))? == 0 {
        return Ok(Vec::new());
    }
    let read = node.read(&mut report)?;
    Ok(report[..read].to_vec())
}

struct FollowedNode {
    watch: Inotify,
    node: PathBuf,
    file: File,
    processes: PathBuf,
    user: Option<User>,
    heard: UnboundedSender<Heard>,
}

async fn follow_users(mut followed: FollowedNode) {
    loop {
        if let Err(error) = followed.watch.events().await {
            log::warn!("no longer following who uses the controller: {error}");
            return;
        }
        time::sleep(USERS_SETTLE_FOR).await;
        if followed.file.metadata().is_ok_and(|node| node.nlink() == 0) {
            send_if_listening(&followed.heard, Heard::Gone);
            return;
        }
        let (processes, node) = (followed.processes.clone(), followed.node.clone());
        let found = task::spawn_blocking(move || users::user_of(&processes, &node)).await;
        let Ok(user) = found else {
            return;
        };
        if user != followed.user {
            followed.user = user;
            send_if_listening(&followed.heard, Heard::UsedBy(user));
        }
    }
}
