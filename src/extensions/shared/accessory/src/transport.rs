use std::fmt::Debug;
use std::io;
use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc::UnboundedSender;

use super::accessory::NeverSent;
use super::bluez::BluezError;
use super::bluez::BluezEvent;

#[derive(Debug, Error)]
pub enum Unwritten {
    #[error(transparent)]
    Forbidden(#[from] NeverSent),
    #[error("{0}")]
    Broke(#[from] io::Error),
    #[error("{0}")]
    Refused(String),
    #[error("nothing was taken for {} s", .0.as_secs())]
    TookNothing(Duration),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Unopened {
    #[error("the accessory has to be set up first")]
    NeedsSetup,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{0}")]
pub struct NotSetUp(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    RowGone,
    NotWanted,
    Stopped { link_wanted: bool },
}

#[derive(Clone, Copy)]
pub struct Target<'a, N> {
    pub device: &'a str,
    pub named: N,
    pub uuids: &'a [String],
}

pub trait Transport: Sized + 'static {
    type Named: Copy + Send + Sync + 'static;
    type Message: Debug + Send + 'static;
    type Frame: ?Sized + Sync + ToOwned<Owned: Debug + Send + 'static>;
    type Handle: Send + 'static;
    type Open: Send + Sync + 'static;
    type Source: Send + 'static;
    type Bluez: Boundary<Self>;

    const LINK_ENDS_WHEN_UNWANTED: bool;

    fn bluez(
        named: Self::Named,
        events: UnboundedSender<BluezEvent<Self::Handle>>,
    ) -> impl Future<Output = Result<Self::Bluez, BluezError>> + Send;

    fn follow(handle: Self::Handle) -> io::Result<(Self::Open, Self::Source)>;

    fn next(
        source: &mut Self::Source,
    ) -> impl Future<Output = io::Result<Option<Self::Message>>> + Send;
}

pub trait Boundary<T: Transport>: Send + 'static {
    type Stack: Stack<T>;

    fn stack(self) -> Self::Stack;
}

pub trait Stack<T: Transport>: Clone + Send + Sync + 'static {
    fn uuids(&self, device: &str) -> impl Future<Output = Result<Vec<String>, BluezError>> + Send;

    fn open(
        &self,
        target: Target<'_, T::Named>,
    ) -> impl Future<Output = Result<Option<T::Handle>, Unopened>> + Send;

    fn write(
        &self,
        open: &T::Open,
        frame: &T::Frame,
    ) -> impl Future<Output = Result<(), Unwritten>> + Send;

    fn set_up(
        &self,
        device: &str,
        named: T::Named,
    ) -> impl Future<Output = Result<(), NotSetUp>> + Send;

    fn let_go(
        &self,
        target: Target<'_, T::Named>,
        leaving: Leaving,
    ) -> impl Future<Output = ()> + Send;

    fn stop(&self) -> impl Future<Output = ()> + Send;
}
