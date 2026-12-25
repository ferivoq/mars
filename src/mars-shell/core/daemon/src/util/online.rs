use std::future;
use std::ops::ControlFlow;

use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::fdo::PropertiesProxy;
use zbus::names::InterfaceName;

use super::jobs::StopOnDrop;
use super::objmgr;

const NETWORKD: &str = "org.freedesktop.network1";
const NETWORKD_PATH: &str = "/org/freedesktop/network1";
const NETWORKD_MANAGER: &str = "org.freedesktop.network1.Manager";
const ONLINE_STATE: &str = "OnlineState";
const OFFLINE: &str = "offline";
const ONLINE: &str = "online";

pub struct OnlineWatch {
    sender: mpsc::UnboundedSender<bool>,
    reports: mpsc::UnboundedReceiver<bool>,
    watching: Option<StopOnDrop>,
}

impl Default for OnlineWatch {
    fn default() -> OnlineWatch {
        let (sender, reports) = mpsc::unbounded_channel();
        OnlineWatch {
            sender,
            reports,
            watching: None,
        }
    }
}

impl OnlineWatch {
    pub fn start(&mut self) {
        let mut task = StopOnDrop::default();
        task.owns(tokio::spawn(report_online(self.sender.clone())).abort_handle());
        self.watching = Some(task);
    }

    pub fn stop(&mut self) {
        self.watching = None;
    }

    pub async fn changed(&mut self) -> bool {
        match self.reports.recv().await {
            Some(online) => online,
            None => future::pending().await,
        }
    }
}

async fn report_online(online: mpsc::UnboundedSender<bool>) {
    let told = |state: &str| match online.send(state != OFFLINE) {
        Ok(()) => ControlFlow::Continue(()),
        Err(_) => ControlFlow::Break(()),
    };
    if let Err(error) = each_state(StartWith::Current, told).await {
        log::info!("networkd's online state: {error}");
        online.send(true).ok();
    }
}

pub async fn came_online() {
    let until_online = |state: &str| {
        if state == ONLINE {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    if let Err(error) = each_state(StartWith::NextChange, until_online).await {
        log::warn!("networkd's online state: {error}");
        future::pending::<()>().await;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StartWith {
    Current,
    NextChange,
}

async fn each_state(
    start: StartWith,
    mut told: impl FnMut(&str) -> ControlFlow<()>,
) -> zbus::Result<()> {
    let connection = objmgr::system_bus().await?;
    let properties = PropertiesProxy::builder(&connection)
        .destination(NETWORKD)?
        .path(NETWORKD_PATH)?
        .build()
        .await?;
    let mut changes = properties.receive_properties_changed().await?;
    if start == StartWith::Current {
        let manager = InterfaceName::from_static_str_unchecked(NETWORKD_MANAGER);
        let state = properties.get(manager, ONLINE_STATE).await?;
        if told(<&str>::try_from(&state)?).is_break() {
            return Ok(());
        }
    }
    while let Some(change) = changes.next().await {
        let args = change.args()?;
        if args.interface_name().as_str() != NETWORKD_MANAGER {
            continue;
        }
        let state = args
            .changed_properties()
            .get(ONLINE_STATE)
            .and_then(|state| <&str>::try_from(state).ok());
        if state.is_some_and(|state| told(state).is_break()) {
            return Ok(());
        }
    }
    Err(zbus::Error::Failure(
        "the bus stopped sending networkd's changes".into(),
    ))
}
