use std::collections::VecDeque;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot::Sender;
use tokio::time;
use tokio::time::Instant;

use super::Characteristics;
use super::Resolved;
use super::le_bluetooth::Call;
use super::le_bluetooth::Flag;
use super::le_bluetooth::LeBluetooth;
use super::le_side;
use super::le_side::LeSide;
use super::opening;
use super::set_up;
use super::set_up::Progress;
use super::set_up::SetUpError;
use crate::bluez;
use crate::bluez::BluezError;
use crate::transport::Leaving;
use crate::transport::NotSetUp;
use crate::transport::Unopened;

const UNDONE_WITHIN: Duration = Duration::from_secs(10);
const UNDONE_WITHIN_WHEN_STOPPING: Duration = Duration::from_millis(400);
const LATE_LE_WITHIN_WHEN_STOPPING: Duration = Duration::from_millis(700);

pub(super) enum Wish {
    Open(Sender<Result<Resolved, Unopened>>),
    SetUp(Sender<Result<(), NotSetUp>>),
    LetGo(Leaving),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CutBy {
    AnyLeaving,
    StoppingOnly,
}

pub(super) struct Owner<G> {
    pub(super) bluez: G,
    pub(super) device: String,
    pub(super) named: Characteristics,
    pub(super) one_search: Arc<Mutex<()>>,
    pub(super) wishes: UnboundedReceiver<Wish>,
    pub(super) waiting: VecDeque<Wish>,
    pub(super) le: LeSide,
    pub(super) stopping: bool,
}

impl<G: LeBluetooth> Owner<G> {
    pub(super) async fn run(mut self) {
        while !self.stopping {
            let wish = match self.waiting.pop_front() {
                Some(wish) => Some(wish),
                None => self.wishes.recv().await,
            };
            match wish {
                Some(Wish::Open(reply)) => self.open(reply).await,
                Some(Wish::SetUp(reply)) => self.set_up(reply).await,
                Some(Wish::LetGo(leaving)) => {
                    self.stopping = is_a_stop(leaving);
                    self.let_le_go().await;
                }
                None => return,
            }
        }
    }

    async fn open(&mut self, mut reply: Sender<Result<Resolved, Unopened>>) {
        if reply.is_closed() {
            return;
        }
        let opening = opening::open(&self.bluez, &self.device, self.named, &mut self.le);
        let leaving = left(&mut self.wishes, &mut self.waiting, CutBy::AnyLeaving);
        let opened = tokio::select! {
            biased;
            leaving = leaving => {
                self.stopping = is_a_stop(leaving);
                None
            }
            () = reply.closed() => None,
            opened = opening => Some(opened),
        };
        match opened {
            Some(Ok(resolved)) => {
                if reply.send(Ok(resolved)).is_err() {
                    self.let_le_go().await;
                }
            }
            Some(Err(error)) => {
                let le_was_touched = self.le.pending || !error.left_le_alone();
                answer(reply, Err(error.into()));
                if le_was_touched {
                    self.let_le_go().await;
                }
            }
            None => self.let_le_go().await,
        }
    }

    async fn set_up(&mut self, reply: Sender<Result<(), NotSetUp>>) {
        let mut progress = Progress::default();
        let set_up = self.paired(&mut progress).await;
        let failed = set_up.is_err();
        if failed {
            self.undo(progress).await;
        }
        answer(reply, set_up.map_err(|error| NotSetUp(error.to_string())));
        if failed || self.stopping {
            self.let_le_go().await;
        }
    }

    async fn paired(&mut self, progress: &mut Progress) -> Result<(), SetUpError> {
        let bonded = le_side::bonded(&self.bluez, &self.device, self.named);
        if bonded.await?.is_some() {
            return Ok(());
        }
        let one_search = Arc::clone(&self.one_search);
        let leaving = left(&mut self.wishes, &mut self.waiting, CutBy::AnyLeaving);
        let turn = tokio::select! {
            biased;
            leaving = leaving => Err(leaving),
            turn = one_search.lock() => Ok(turn),
        };
        let _turn = turn.map_err(|leaving| self.left_by(leaving))?;
        let deadline = Instant::now() + set_up::SET_UP_WITHIN;
        let reaching = set_up::reached(&self.bluez, &self.device, self.named, progress);
        let leaving = left(&mut self.wishes, &mut self.waiting, CutBy::AnyLeaving);
        let reached = tokio::select! {
            biased;
            leaving = leaving => Err(leaving),
            reached = time::timeout_at(deadline, reaching) => Ok(reached),
        };
        let le_side = in_time(reached.map_err(|leaving| self.left_by(leaving))?)?;
        let pairing = set_up::paired(&self.bluez, &self.device, &le_side);
        let leaving = left(&mut self.wishes, &mut self.waiting, CutBy::StoppingOnly);
        let paired = tokio::select! {
            biased;
            leaving = leaving => Err(leaving),
            paired = time::timeout_at(deadline, pairing) => Ok(paired),
        };
        let classic_was_up = in_time(paired.map_err(|leaving| self.left_by(leaving))?)?;
        let bonded = le_side::bonded(&self.bluez, &self.device, self.named);
        self.le.object = bonded.await?.unwrap_or(le_side);
        let finishing =
            set_up::finished(&self.bluez, &self.device, &self.le.object, classic_was_up);
        let leaving = left(&mut self.wishes, &mut self.waiting, CutBy::StoppingOnly);
        tokio::select! {
            biased;
            leaving = leaving => self.stopping = is_a_stop(leaving),
            () = finishing => {}
        }
        Ok(())
    }

    fn left_by(&mut self, leaving: Leaving) -> SetUpError {
        self.stopping = is_a_stop(leaving);
        SetUpError::Left
    }

    async fn undo(&mut self, mut progress: Progress) {
        let stopping = set_up::search_stopped(&self.bluez, &self.device, &mut progress);
        if time::timeout(self.undone_within(), stopping).await.is_err() {
            log::info!("{}: the search was not stopped in time", self.device);
        }
        let Some(le_side) = progress.le_side else {
            return;
        };
        match set_up::letting_go_of(&self.device, &le_side) {
            Call::DisconnectLe => self.le.pending = true,
            call => self.undone(&le_side, call).await,
        }
    }

    async fn let_le_go(&mut self) {
        let is_up = self.le_is_up().await;
        if is_up || self.le_comes_up_late().await {
            self.le.pending = false;
            self.undone(&self.le.object, Call::DisconnectLe).await;
        }
    }

    async fn le_comes_up_late(&mut self) -> bool {
        let is_taken_over = self.waiting.iter().any(needs_le);
        if is_taken_over || !mem::take(&mut self.le.pending) {
            return false;
        }
        let mut changes = match self.bluez.changes(&self.le.object).await {
            Ok(changes) => changes,
            Err(error) => {
                log::warn!("{}: watching for a late LE link: {error}", self.device);
                return false;
            }
        };
        if self.le_is_up().await {
            return true;
        }
        loop {
            let within = if self.stopping {
                LATE_LE_WITHIN_WHEN_STOPPING
            } else {
                bluez::CONNECT_WITHIN
            };
            let le_up = opening::turned_on(&mut changes, Flag::LeConnected);
            let wish = tokio::select! {
                biased;
                le_up = time::timeout(within, le_up) => return matches!(le_up, Ok(true)),
                wish = self.wishes.recv(), if !self.stopping => wish,
            };
            match wish {
                Some(Wish::LetGo(leaving)) => self.stopping = is_a_stop(leaving),
                Some(wish) => {
                    self.le.pending = true;
                    self.waiting.push_back(wish);
                    return false;
                }
                None => self.stopping = true,
            }
        }
    }

    async fn le_is_up(&self) -> bool {
        let is_up = self.bluez.flag(&self.le.object, Flag::LeConnected).await;
        is_up.unwrap_or_else(|error| {
            log::info!("{}: reading whether LE is up: {error}", self.device);
            false
        })
    }

    async fn undone(&self, object: &str, call: Call) {
        let within = self.undone_within();
        let undone = time::timeout(within, self.bluez.call(object, call)).await;
        let undone = undone.unwrap_or(Err(BluezError::Unanswered(within)));
        if let Err(error) = undone {
            log::info!("{}: {call:?} at {object}: {error}", self.device);
        }
    }

    fn undone_within(&self) -> Duration {
        if self.stopping {
            UNDONE_WITHIN_WHEN_STOPPING
        } else {
            UNDONE_WITHIN
        }
    }
}

fn needs_le(wish: &Wish) -> bool {
    matches!(wish, Wish::Open(_) | Wish::SetUp(_))
}

fn is_a_stop(leaving: Leaving) -> bool {
    matches!(leaving, Leaving::Stopped { .. })
}

fn in_time<T>(done: Result<Result<T, SetUpError>, time::error::Elapsed>) -> Result<T, SetUpError> {
    done.unwrap_or(Err(SetUpError::TookTooLong(set_up::SET_UP_WITHIN)))
}

fn answer<T>(reply: Sender<T>, answer: T) {
    if reply.send(answer).is_err() {
        log::debug!("nobody waits for this answer about the accessory any more");
    }
}

async fn left(
    wishes: &mut UnboundedReceiver<Wish>,
    waiting: &mut VecDeque<Wish>,
    cut_by: CutBy,
) -> Leaving {
    loop {
        match wishes.recv().await {
            Some(Wish::LetGo(leaving)) if is_a_stop(leaving) || cut_by == CutBy::AnyLeaving => {
                return leaving;
            }
            Some(wish) => waiting.push_back(wish),
            None => return Leaving::Stopped { link_wanted: false },
        }
    }
}
