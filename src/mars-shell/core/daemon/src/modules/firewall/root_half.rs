use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mailbox::CmdError;
use crate::util::root_socket::{self, PASSWORD_ASK_WITHIN, READ_WITHIN, RootFailure, Wording};
use crate::util::system_root;

const SOCKET: &str = "run/mars/firewall.sock";
const STATUS: &str = "status";
const FAILED: &str = "failed";
const NOT_INSTALLED: &str = "ufw is not installed";
const UFW_MISSING: &str = "The firewall (ufw) isn't installed yet: run setup.sh.";
const WORDING: Wording = Wording {
    not_set_up: "Firewall control isn't set up yet: run setup.sh.",
    denied: "The firewall wasn't changed: not allowed.",
    unanswered: "The firewall's helper didn't answer.",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RowKind {
    App,
    Port,
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) kind: RowKind,
    pub(super) name: Option<String>,
    pub(super) ports: Vec<String>,
    pub(super) from: Vec<String>,
    pub(super) place: String,
    pub(super) trusted: bool,
    pub(super) public: bool,
    pub(super) default_public: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum NetworkKind {
    Wifi,
    Wired,
    Mobile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum AlwaysPublic {
    #[serde(rename = "")]
    No,
    Open,
    NoRouter,
    Mobile,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Network {
    pub(super) id: String,
    pub(super) kind: NetworkKind,
    pub(super) name: String,
    pub(super) router: String,
    pub(super) current: bool,
    pub(super) locked: AlwaysPublic,
    pub(super) trusted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub(super) struct FirewallState {
    pub(super) on: bool,
    pub(super) blocked: bool,
    pub(super) decided: bool,
    pub(super) rows: Vec<Row>,
    pub(super) networks: Vec<Network>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    pub(super) changes: String,
    request: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Switches {
    on: Option<bool>,
    blocked: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Place {
    Trusted,
    Public,
}

#[derive(Debug, Deserialize, Serialize)]
struct Reach {
    id: String,
    place: Place,
    on: bool,
}

#[derive(Debug, Deserialize, Serialize)]
struct Named {
    id: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Protocol {
    Tcp,
    Udp,
    Both,
}

#[derive(Debug, Deserialize, Serialize)]
struct NewPort {
    name: String,
    ports: String,
    protocol: Protocol,
}

#[derive(Debug, Deserialize, Serialize)]
struct Nothing {}

impl Step {
    fn plain(changes: &str, request: &str) -> Step {
        Step {
            changes: changes.into(),
            request: request.into(),
        }
    }

    fn with(changes: String, verb: &str, args: &impl Serialize) -> Result<Step, CmdError> {
        let args = serde_json::to_string(args)
            .map_err(|error| CmdError::bad_request(error.to_string()))?;
        Ok(Step {
            changes,
            request: format!("{verb} {args}"),
        })
    }
}

pub(super) fn steps(verb: &str, args: &Value) -> Result<Vec<Step>, CmdError> {
    let step = match verb {
        "firewall.set" => return Ok(switched(&read(args)?)),
        "firewall.reach" => {
            let reach: Reach = read(args)?;
            Step::with(reach.id.clone(), "reach", &reach)
        }
        "firewall.trust" | "firewall.untrust" => {
            let network: Named = read(args)?;
            let verb = if verb == "firewall.trust" {
                "trust"
            } else {
                "untrust"
            };
            Step::with(network.id.clone(), verb, &network)
        }
        "firewall.allow" => Step::with("allow".into(), "allow", &read::<NewPort>(args)?),
        "firewall.remove" => {
            let row: Named = read(args)?;
            Step::with(row.id.clone(), "remove", &row)
        }
        "firewall.defaults" => Step::with("defaults".into(), "defaults", &Nothing {}),
        _ => return Err(CmdError::unknown(format!("no command {verb}"))),
    };
    Ok(vec![step?])
}

fn read<A: DeserializeOwned>(args: &Value) -> Result<A, CmdError> {
    serde_json::from_value(args.clone()).map_err(|error| CmdError::bad_request(error.to_string()))
}

fn switched(wanted: &Switches) -> Vec<Step> {
    let blocked = wanted
        .blocked
        .map(|blocked| Step::plain("blocked", if blocked { "block" } else { "unblock" }));
    let on = wanted
        .on
        .map(|on| Step::plain("on", if on { "on" } else { "off" }));
    blocked.into_iter().chain(on).collect()
}

pub(super) fn trust(network: &str) -> Result<Vec<Step>, CmdError> {
    steps("firewall.trust", &serde_json::json!({ "id": network }))
}

pub(super) fn open_everywhere(row: &str) -> Result<Vec<Step>, CmdError> {
    steps(
        "firewall.reach",
        &serde_json::json!({"id": row, "place": Place::Public, "on": true}),
    )
}

pub(super) struct RootHalf {
    root: PathBuf,
}

impl RootHalf {
    #[must_use]
    pub(super) fn of_system() -> RootHalf {
        RootHalf {
            root: system_root(),
        }
    }

    #[must_use]
    pub(super) fn path(&self, under_root: &str) -> PathBuf {
        self.root.join(under_root)
    }

    pub(super) fn state(&self) -> Result<FirewallState, CmdError> {
        let told = root_socket::told(&self.root.join(SOCKET), STATUS, READ_WITHIN)
            .map_err(|failure| refusal(&failure))?;
        serde_json::from_str(&told).map_err(|error| {
            CmdError::new(FAILED, format!("the firewall's state didn't read: {error}"))
        })
    }

    pub(super) fn change(&self, steps: &[Step]) -> Result<(), CmdError> {
        for step in steps {
            root_socket::asked(&self.root.join(SOCKET), &step.request, PASSWORD_ASK_WITHIN)
                .map_err(|failure| refusal(&failure))?;
        }
        Ok(())
    }
}

fn refusal(failure: &RootFailure) -> CmdError {
    match failure {
        RootFailure::Refused(reason) if reason == NOT_INSTALLED => {
            CmdError::unavailable(UFW_MISSING.into())
        }
        RootFailure::Io(_) | RootFailure::Refused(_) | RootFailure::Unanswered => {
            failure.to_cmd_error(&WORDING)
        }
    }
}
