use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;

use mars_link_core::lock;
use tokio::sync::mpsc;
use zbus::fdo;
use zbus::interface;
use zbus::zvariant::OwnedValue;

use super::Event;
use super::Wish;
use super::call::View;

pub(super) const BUS_NAME: &str = "org.mars.Inbox.Phone";
pub(super) const OBJECT_PATH: &str = "/org/mars/Inbox";
const CONNECTED: &str = "connected";
const BUSY: &str = "Calls are busy, try again";
const ONLY_ON_PHONE: &str = "This call can only be answered on the phone";

pub(super) struct Phone {
    view: Arc<Mutex<View>>,
    wishes: mpsc::Sender<Event>,
}

impl Phone {
    pub(super) fn new(view: Arc<Mutex<View>>, wishes: mpsc::Sender<Event>) -> Self {
        Self { view, wishes }
    }
}

impl Phone {
    fn queue(&self, wish: Wish) -> fdo::Result<()> {
        self.wishes
            .try_send(Event::Wish(wish))
            .map_err(|_| fdo::Error::Failed(BUSY.to_owned()))
    }
}

#[interface(name = "org.mars.Inbox1")]
impl Phone {
    fn answer(&self) -> fdo::Result<()> {
        let answerable = lock(&self.view)
            .call
            .as_ref()
            .is_some_and(|call| call.answer_press().is_some());
        if !answerable {
            return Err(fdo::Error::Failed(ONLY_ON_PHONE.to_owned()));
        }
        self.queue(Wish::Answer)
    }

    fn hang_up(&self) -> fdo::Result<()> {
        self.queue(Wish::HangUp)
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn state(&self) -> String {
        CONNECTED.to_owned()
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn unread(&self) -> u32 {
        0
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn chats(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn account(&self) -> String {
        lock(&self.view).account.clone()
    }

    #[zbus(property)]
    fn call(&self) -> HashMap<String, OwnedValue> {
        lock(&self.view)
            .call
            .as_ref()
            .map(super::call::DeviceCall::dict)
            .unwrap_or_default()
    }
}
