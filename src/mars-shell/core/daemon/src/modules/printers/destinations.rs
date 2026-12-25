use super::tools;
use crate::mailbox::CmdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Added,
    Found,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Destination {
    pub(super) queue: String,
    pub(super) kind: Kind,
}

pub(super) async fn all() -> Result<Vec<Destination>, CmdError> {
    let out = tools::output("lpstat", &["-l", "-e"], tools::LOCAL_WITHIN).await?;
    let listed = String::from_utf8_lossy(&out.stdout);
    Ok(listed.lines().filter_map(destination).collect())
}

fn destination(line: &str) -> Option<Destination> {
    let mut words = line.split(' ');
    let queue = words.next().filter(|queue| !queue.is_empty())?;
    let kind = match words.next()? {
        "permanent" => Kind::Added,
        "temporary" | "network" => Kind::Found,
        _ => return None,
    };
    Some(Destination {
        queue: queue.to_string(),
        kind,
    })
}
