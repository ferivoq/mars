use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::Duration;

use mars_ext::util::send_if_listening;
use tokio::sync::Mutex as TurnMutex;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;
use tokio::task::JoinSet;
use tokio::time;

use super::Characteristics;
use super::Gatt;
use super::OpenLink;
use super::Operation;
use super::Resolved;
use super::le_bluetooth::LeBluetooth;
use super::le_side::LeSide;
use super::owner::Owner;
use super::owner::Wish;
use super::reading::Wanted;
use crate::accessory::NeverSent;
use crate::bluez::BluezError;
use crate::transport::Boundary;
use crate::transport::Leaving;
use crate::transport::NotSetUp;
use crate::transport::Stack;
use crate::transport::Target;
use crate::transport::Unopened;
use crate::transport::Unwritten;

const STOPPED_WITHIN: Duration = Duration::from_millis(1_500);
const STOPPING: &str = "the program is stopping";

struct Running {
    wishes: BTreeMap<String, UnboundedSender<Wish>>,
    owners: JoinSet<()>,
}

#[derive(Clone)]
pub struct Owners<G> {
    bluez: G,
    running: Arc<Mutex<Option<Running>>>,
    one_search: Arc<TurnMutex<()>>,
}

impl<G: LeBluetooth> Boundary<Gatt> for G {
    type Stack = Owners<G>;

    fn stack(self) -> Owners<G> {
        let running = Running {
            wishes: BTreeMap::new(),
            owners: JoinSet::new(),
        };
        Owners {
            bluez: self,
            running: Arc::new(Mutex::new(Some(running))),
            one_search: Arc::default(),
        }
    }
}

impl<G: LeBluetooth> Owners<G> {
    fn wish(&self, device: &str, named: Characteristics, wish: Wish) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Running { wishes, owners }) = running.as_mut() else {
            return;
        };
        let to_owner = wishes.entry(device.to_string()).or_insert_with(|| {
            let (to_owner, received) = mpsc::unbounded_channel();
            let owner = Owner {
                bluez: self.bluez.clone(),
                device: device.to_string(),
                named,
                one_search: Arc::clone(&self.one_search),
                wishes: received,
                waiting: VecDeque::new(),
                le: LeSide {
                    object: device.to_string(),
                    pending: false,
                },
                stopping: false,
            };
            owners.spawn(owner.run());
            to_owner
        });
        send_if_listening(to_owner, wish);
    }
}

impl<G: LeBluetooth> Stack<Gatt> for Owners<G> {
    async fn uuids(&self, device: &str) -> Result<Vec<String>, BluezError> {
        self.bluez.uuids(device).await
    }

    async fn open(
        &self,
        target: Target<'_, Characteristics>,
    ) -> Result<Option<Resolved>, Unopened> {
        let (reply, opened) = oneshot::channel();
        self.wish(target.device, target.named, Wish::Open(reply));
        let opened = opened.await;
        let opened = opened.unwrap_or_else(|_| Err(Unopened::Failed(STOPPING.to_string())));
        opened.map(Some)
    }

    async fn write(&self, open: &OpenLink, operation: &Operation) -> Result<(), Unwritten> {
        match operation {
            Operation::Read(characteristic) => {
                let held = open.held(characteristic, |found| found.read)?;
                let wanted = Wanted {
                    characteristic: held.found.characteristic,
                    path: held.path.clone(),
                };
                send_if_listening(&open.wanted, wanted);
                Ok(())
            }
            Operation::Write {
                characteristic,
                value,
            } => {
                if value.is_empty() {
                    let empty = NeverSent(format!("an empty value for {characteristic}"));
                    return Err(empty.into());
                }
                let held = open.held(characteristic, |found| found.write)?;
                match self.bluez.write(&held.path, value).await {
                    Ok(()) => Ok(()),
                    Err(BluezError::Unanswered(within)) => Err(Unwritten::TookNothing(within)),
                    Err(error) => Err(Unwritten::Refused(error.to_string())),
                }
            }
        }
    }

    async fn set_up(&self, device: &str, named: Characteristics) -> Result<(), NotSetUp> {
        let (reply, set_up) = oneshot::channel();
        self.wish(device, named, Wish::SetUp(reply));
        let set_up = set_up.await;
        set_up.unwrap_or_else(|_| Err(NotSetUp(STOPPING.to_string())))
    }

    async fn let_go(&self, target: Target<'_, Characteristics>, leaving: Leaving) {
        self.wish(target.device, target.named, Wish::LetGo(leaving));
    }

    async fn stop(&self) {
        let running = self.running.lock();
        let running = running.unwrap_or_else(PoisonError::into_inner).take();
        let Some(Running { wishes, mut owners }) = running else {
            return;
        };
        drop(wishes);
        let ended = async { while owners.join_next().await.is_some() {} };
        if time::timeout(STOPPED_WITHIN, ended).await.is_err() {
            log::warn!("the accessories' LE links were not all let go in time");
        }
    }
}
