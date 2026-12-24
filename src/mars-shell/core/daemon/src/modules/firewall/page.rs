use serde_json::{Value, json};

use super::listening::Listener;
use super::ports;
use super::root_half::{AlwaysPublic, FirewallState, Network, NetworkKind, Row, RowKind};
use super::words;

const FIRST_PASSING_PORT: u16 = 32768;

#[must_use]
pub(super) fn listed_rows(state: &FirewallState, listeners: &[Listener]) -> Vec<Row> {
    state
        .rows
        .iter()
        .filter(|row| row.id != words::SSH || is_running(row, listeners))
        .cloned()
        .collect()
}

#[must_use]
pub(super) fn is_running(row: &Row, listeners: &[Listener]) -> bool {
    listeners.iter().any(|listener| covers(row, listener.port))
}

fn covers(row: &Row, port: u16) -> bool {
    let limited = !row.from.is_empty() || !row.place.is_empty();
    ports::cover_tcp(&row.ports, port) && !(limited && row.ports.is_empty())
}

#[must_use]
pub(super) fn fields(state: &FirewallState, listeners: &[Listener]) -> Value {
    let rows = listed_rows(state, listeners);
    json!({
        "on": state.on,
        "blocked": state.blocked,
        "networks": state.networks.iter().map(|network| network_json(network, &rows, state))
            .collect::<Vec<_>>(),
        "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
        "changed": state.decided && rows.iter().any(differs_from_default),
        "shut_out": shut_out(&rows, listeners),
    })
}

fn row_json(row: &Row) -> Value {
    json!({
        "id": row.id,
        "title": words::row_title(row),
        "about": words::row_about(row),
        "ports": ports::words(&row.ports),
        "removable": row.kind != RowKind::App,
        "trusted": row.trusted,
        "public": row.public,
    })
}

fn network_json(network: &Network, rows: &[Row], state: &FirewallState) -> Value {
    json!({
        "id": network.id,
        "wired": network.kind == NetworkKind::Wired,
        "title": words::network_title(network),
        "about": words::network_about(network),
        "reach": words::reached_on(network, rows, state),
        "current": network.current,
        "trusted": network.trusted,
        "always_public": network.locked != AlwaysPublic::No,
    })
}

fn differs_from_default(row: &Row) -> bool {
    !row.trusted || row.public != row.default_public
}

fn shut_out(rows: &[Row], listeners: &[Listener]) -> Vec<Value> {
    let mut seen: Vec<(&str, u16)> = Vec::new();
    for listener in listeners {
        let Some(program) = listener.program.as_deref() else {
            continue;
        };
        let covered = rows.iter().any(|row| covers(row, listener.port));
        if listener.port < FIRST_PASSING_PORT
            && !covered
            && !seen.contains(&(program, listener.port))
        {
            seen.push((program, listener.port));
        }
    }
    seen.sort_unstable();
    seen.into_iter()
        .map(|(program, port)| {
            json!({"id": format!("{program}:{port}"), "program": program, "port": port.to_string()})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(decided: bool, row: &Value) -> FirewallState {
        serde_json::from_value(json!({
            "on": true, "blocked": false, "decided": decided, "rows": [row], "networks": [],
        }))
        .unwrap()
    }

    fn every_port(from: &[&str], place: &str) -> Value {
        json!({"id": "port:any", "kind": "rule", "name": null, "about": "", "ports": [],
               "from": from, "place": place, "trusted": true, "public": false,
               "default_public": true})
    }

    fn blog() -> [Listener; 1] {
        let mut blog = Listener::unnamed(8000);
        blog.program = Some("blog".into());
        [blog]
    }

    #[test]
    fn a_rule_for_every_port_of_one_place_lets_no_program_in_everywhere() {
        for (from, place, shut_out) in [
            (&["192.168.1.5"][..], "", 1),
            (&[], "On virbr0", 1),
            (&[], "", 0),
        ] {
            let page = fields(&state(true, &every_port(from, place)), &blog());
            assert_eq!(page["shut_out"].as_array().unwrap().len(), shut_out);
        }
    }

    #[test]
    fn nothing_counts_as_changed_before_the_first_choices() {
        assert_eq!(
            fields(&state(false, &every_port(&[], "")), &[])["changed"],
            false
        );
        assert_eq!(
            fields(&state(true, &every_port(&[], "")), &[])["changed"],
            true
        );
    }
}
