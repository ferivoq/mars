use std::fs;
use std::path::Path;

use futures_lite::StreamExt;
use mars_link_core::NodeHandle;
use tokio::sync::watch;
use zbus::Connection;
use zbus::fdo::PropertiesProxy;
use zbus::proxy::CacheProperties;

const HOSTNAMED: &str = "org.freedesktop.hostname1";
const HOSTNAMED_PATH: &str = "/org/freedesktop/hostname1";
const MACHINE_INFO: &str = "/etc/machine-info";
const PRETTY_NAME: &str = "PRETTY_HOSTNAME=";
const FALLBACK: &str = "Laptop";

pub(crate) struct LaptopName {
    name: watch::Sender<String>,
}

impl LaptopName {
    pub(crate) fn read() -> Self {
        Self {
            name: watch::Sender::new(current()),
        }
    }

    pub(crate) fn now(&self) -> String {
        self.name.borrow().clone()
    }

    pub(crate) fn changes(&self) -> watch::Receiver<String> {
        self.name.subscribe()
    }

    pub(crate) async fn follow(self, system: Connection, node: NodeHandle) {
        if let Err(error) = self.follow_until_stopped(&system, &node).await {
            log::warn!("a new computer name is heard only at the next start: {error}");
        }
    }

    async fn follow_until_stopped(
        &self,
        system: &Connection,
        node: &NodeHandle,
    ) -> zbus::Result<()> {
        let mut changes = PropertiesProxy::builder(system)
            .destination(HOSTNAMED)?
            .path(HOSTNAMED_PATH)?
            .cache_properties(CacheProperties::No)
            .build()
            .await?
            .receive_properties_changed()
            .await?;
        loop {
            let name = current();
            let renamed = self.name.send_if_modified(|shown| {
                let differs = *shown != name;
                shown.clone_from(&name);
                differs
            });
            let node_runs = !renamed || node.set_name(name).await.is_ok();
            if !node_runs || changes.next().await.is_none() {
                return Ok(());
            }
        }
    }
}

fn current() -> String {
    pretty_name(Path::new(MACHINE_INFO))
        .or_else(|| nix::unistd::gethostname().ok()?.into_string().ok())
        .unwrap_or_else(|| FALLBACK.to_owned())
}

fn pretty_name(machine_info: &Path) -> Option<String> {
    let text = fs::read_to_string(machine_info).ok()?;
    let written = text
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix(PRETTY_NAME))?;
    let name = unquoted(written);
    (!name.trim().is_empty()).then_some(name)
}

fn unquoted(written: &str) -> String {
    let quoted = ['"', '\'']
        .into_iter()
        .find_map(|quote| written.strip_prefix(quote)?.strip_suffix(quote));
    let mut name = String::with_capacity(written.len());
    let mut characters = quoted.unwrap_or(written).chars();
    while let Some(character) = characters.next() {
        name.extend(if character == '\\' {
            characters.next()
        } else {
            Some(character)
        });
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_as_hostnamed_writes_it() {
        for (written, name) in [
            ("\"Alice’s Laptop\"", "Alice’s Laptop"),
            ("Study", "Study"),
            ("\"The \\\"big\\\" one\"", "The \"big\" one"),
            ("'Study Desk'", "Study Desk"),
            ("\"", "\""),
        ] {
            assert_eq!(unquoted(written), name);
        }
    }

    #[test]
    fn an_empty_or_missing_pretty_name_is_none() {
        let file = std::env::temp_dir().join(format!("mars-link-name-{}", std::process::id()));
        fs::write(&file, "CHASSIS=laptop\nPRETTY_HOSTNAME=\"\"\n").unwrap();
        assert_eq!(pretty_name(&file), None);
        fs::write(&file, "PRETTY_HOSTNAME=\"Study Desk\"\n").unwrap();
        assert_eq!(pretty_name(&file).as_deref(), Some("Study Desk"));
        fs::remove_file(&file).unwrap();
        assert_eq!(pretty_name(&file), None);
    }
}
