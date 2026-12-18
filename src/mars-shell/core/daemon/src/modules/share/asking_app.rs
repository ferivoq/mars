use std::time::Duration;

use futures_util::StreamExt;
use tokio::time::Instant;
use zbus::fdo::{DBusProxy, MonitoringProxy};
use zbus::message::Type as MessageType;
use zbus::names::BusName;
use zbus::{Connection, MatchRule, MessageStream};

const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const SELECT_SOURCES: &str = "SelectSources";
pub(super) const FRESH_FOR: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub pid: u32,
    pub at: Instant,
}

impl Asked {
    #[must_use]
    pub(super) fn names_a_pick_begun(&self, began: Instant) -> bool {
        self.at + FRESH_FOR >= began && self.at <= began + FRESH_FOR
    }
}

pub(super) struct AskingApps {
    stream: MessageStream,
    bus: Connection,
}

impl AskingApps {
    pub(super) async fn watch() -> zbus::Result<AskingApps> {
        let monitor = zbus::connection::Builder::session()?.build().await?;
        let rule = MatchRule::builder()
            .msg_type(MessageType::MethodCall)
            .interface(SCREEN_CAST)?
            .member(SELECT_SOURCES)?
            .build();
        let stream = MessageStream::from(&monitor);
        MonitoringProxy::new(&monitor)
            .await?
            .become_monitor(&[rule], 0)
            .await?;
        let bus = Connection::session().await?;
        Ok(AskingApps { stream, bus })
    }

    pub(super) async fn next(&mut self) -> Option<Asked> {
        loop {
            let Ok(message) = self.stream.next().await? else {
                continue;
            };
            let header = message.header();
            let Some(sender) = header.sender() else {
                continue;
            };
            let at = Instant::now();
            if let Some(pid) = self.pid_of(sender.as_str()).await {
                return Some(Asked { pid, at });
            }
        }
    }

    async fn pid_of(&self, sender: &str) -> Option<u32> {
        let name = BusName::try_from(sender).ok()?;
        DBusProxy::new(&self.bus)
            .await
            .ok()?
            .get_connection_unix_process_id(name)
            .await
            .ok()
    }
}
