use super::ports;
use super::root_half::{AlwaysPublic, FirewallState, Network, NetworkKind, Row, RowKind};

pub(super) const SSH: &str = "SSH";
const MARS_LINK: &str = "Mars Link";
const LOCAL_SEND: &str = "LocalSend";
const WIRED_TITLE: &str = "Wired network";
const MOBILE_TITLE: &str = "Mobile data";
const UNKNOWN_WIFI_TITLE: &str = "Wi-Fi";
const NOTHING_REACHED: &str = "Other devices can't reach anything on this computer";
const NAMED_AT_MOST: usize = 3;

#[must_use]
pub(super) fn row_title(row: &Row) -> String {
    match &row.name {
        Some(name) => name.clone(),
        None => ports::title(&row.ports),
    }
}

#[must_use]
pub(super) fn row_about(row: &Row) -> String {
    match (row.kind, row.id.as_str()) {
        (RowKind::App, MARS_LINK) => "Your paired phones and tablets".into(),
        (RowKind::App, LOCAL_SEND) => "Files sent from nearby devices".into(),
        (RowKind::App, SSH) => "Signing in from a terminal".into(),
        (RowKind::App, _) => String::new(),
        (RowKind::Port, _) => "Allowed by you".into(),
        (RowKind::Rule, _) => rule_about(row),
    }
}

fn rule_about(row: &Row) -> String {
    let from = (!row.from.is_empty()).then(|| format!("From {}", row.from.join(", ")));
    let place = (!row.place.is_empty()).then(|| row.place.clone());
    let limits: Vec<String> = from.into_iter().chain(place).collect();
    if limits.is_empty() {
        "Added in a terminal".into()
    } else {
        limits.join(" · ")
    }
}

#[must_use]
pub(super) fn network_title(network: &Network) -> String {
    match network.kind {
        NetworkKind::Wifi if network.name.is_empty() => UNKNOWN_WIFI_TITLE.into(),
        NetworkKind::Wifi => network.name.clone(),
        NetworkKind::Wired => WIRED_TITLE.into(),
        NetworkKind::Mobile => MOBILE_TITLE.into(),
    }
}

#[must_use]
pub(super) fn network_about(network: &Network) -> String {
    match network.locked {
        AlwaysPublic::Open => "Always public, because it has no password".into(),
        AlwaysPublic::NoRouter => {
            "Always public, because it has no router to recognise it by".into()
        }
        AlwaysPublic::Mobile => "Always public".into(),
        AlwaysPublic::Unknown => "Public, because Mars can't tell which network it is".into(),
        AlwaysPublic::No if network.router.is_empty() => String::new(),
        AlwaysPublic::No => format!("Router {}", network.router),
    }
}

#[must_use]
pub(super) fn reached_on(network: &Network, rows: &[Row], state: &FirewallState) -> String {
    let reached: Vec<String> = rows
        .iter()
        .filter(|row| {
            !state.blocked
                && if network.trusted {
                    row.trusted
                } else {
                    row.public
                }
        })
        .map(row_title)
        .collect();
    if reached.is_empty() {
        return NOTHING_REACHED.into();
    }
    format!("Other devices can reach {}", listed(&reached))
}

#[must_use]
pub(super) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        few if few.len() <= NAMED_AT_MOST => {
            let (last, others) = few.split_last().expect("at least two names are left");
            format!("{} and {last}", others.join(", "))
        }
        many => {
            let (named, more) = many.split_at(NAMED_AT_MOST - 1);
            format!("{} and {} more", named.join(", "), more.len())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_long_list_ends_in_how_many_more() {
        assert_eq!(listed(&names(&["A"])), "A");
        assert_eq!(listed(&names(&["A", "B"])), "A and B");
        assert_eq!(listed(&names(&["A", "B", "C"])), "A, B and C");
        assert_eq!(
            listed(&names(&["A", "B", "C", "D", "E"])),
            "A, B and 3 more"
        );
    }
}
