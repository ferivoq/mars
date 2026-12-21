mod about;
mod bluez;
mod buds;
#[cfg(test)]
mod captures;
mod choices;
mod device;
mod forbidden;
mod frame;
mod gestures;
mod link;
mod message;
mod model;
mod rfcomm;
mod settings;
mod status_layout;
mod switch;
mod watcher;

use mars_ext::Core;
use mars_ext::Events;

use watcher::Watcher;

pub async fn serve(core: Core, events: Events) -> anyhow::Result<()> {
    Watcher::new(core).await?.run(events).await
}
