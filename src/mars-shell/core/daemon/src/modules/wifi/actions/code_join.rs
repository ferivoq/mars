use std::time::Duration;

use serde_json::json;
use tokio::time::Instant;

use super::super::Watcher;
use super::super::join_code::JoinCode;
use super::super::view::{self, OFFLINE, Read};
use super::{ALREADY_CONNECTED, Act, Acting, WRONG_PASSWORD_ENDS, args, missing};
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::util::bus_call::CallError;

const WI_FI_OFF: &str = "Turn on Wi-Fi first.";
const STILL_JOINING: &str = "Still joining another network.";
const JOINED_ANOTHER: &str = "Another network was joined instead.";
const SCANS_FOR_A_CODE: u8 = 2;
const SEEK_WITHIN: Duration = Duration::from_secs(20);
const SAVED_PASSWORD_REFUSED_ENDS: [&str; 2] = ["Failed", "Timeout"];
const CALLED_OFF_ENDS: [&str; 2] = ["Aborted", "Canceled"];

#[derive(Clone)]
pub(in crate::modules::wifi) struct CodeJoin {
    network: String,
    name: String,
    password: Option<String>,
    tried_again: bool,
}

pub(super) struct Seeking {
    code: JoinCode,
    reply: Reply,
    scans_left: u8,
    until: Instant,
}

impl CodeJoin {
    fn to(network: String, code: JoinCode) -> CodeJoin {
        CodeJoin {
            network,
            name: code.name,
            password: code.password,
            tried_again: false,
        }
    }

    pub(super) fn failure(&self, error: &CallError) -> String {
        let name = &self.name;
        match error.short_name() {
            "NotFound" => out_of_range(name),
            "InvalidFormat" => {
                format!("The password in the code for “{name}” isn’t 8 to 63 characters long.")
            }
            _ => format!("Couldn’t join “{name}”."),
        }
    }

    fn wrong_password(&self) -> String {
        format!("“{}” didn’t take the password in this code.", self.name)
    }

    fn may_replace_the_saved_password(&self, ended: &str, gave: bool) -> bool {
        !gave
            && !self.tried_again
            && self.password.is_some()
            && SAVED_PASSWORD_REFUSED_ENDS.contains(&ended)
    }
}

fn out_of_range(name: &str) -> String {
    format!("“{name}” is out of range.")
}

fn another_kind(name: &str) -> String {
    format!("The “{name}” in range isn’t the one in this code.")
}

fn network_of(code: &JoinCode, s: &Read) -> Option<String> {
    s.networks
        .iter()
        .find(|n| n.name == code.name && n.kind == code.network_kind())
        .map(|n| n.path.clone())
}

fn has_namesake(code: &JoinCode, s: &Read) -> bool {
    s.networks.iter().any(|n| n.name == code.name)
}

fn failed(text: String) -> CmdError {
    CmdError::new("failed", text)
}

impl Acting {
    pub(super) fn sought_name(&self) -> Option<&str> {
        self.seeking
            .as_ref()
            .map(|seeking| seeking.code.name.as_str())
    }

    pub(in crate::modules::wifi) fn seek_deadline(&self) -> Option<Instant> {
        self.seeking.as_ref().map(|seeking| seeking.until)
    }

    pub(super) fn code_password(&self, network: &str) -> Option<String> {
        self.code
            .as_ref()
            .filter(|code| code.network == network)
            .and_then(|code| code.password.clone())
    }
}

impl Watcher {
    pub(super) fn join_code(&mut self, cmd: Cmd, s: &Read) {
        let Some(text) = args::lenient_text(&cmd.args, "text") else {
            return cmd.reply.err(missing("text"));
        };
        let code = match JoinCode::read(text) {
            Ok(code) => code,
            Err(unusable) => return cmd.reply.err(failed(unusable.told())),
        };
        let Some(device) = s.device.clone() else {
            return cmd.reply.err(CmdError::not_found("no Wi-Fi device".into()));
        };
        if OFFLINE.contains(&s.state.as_str()) {
            return cmd.reply.err(failed(WI_FI_OFF.into()));
        }
        if self.acting.code.is_some()
            || self.acting.hidden.is_some()
            || self.acting.seeking.is_some()
        {
            return cmd.reply.err(CmdError::new("busy", STILL_JOINING.into()));
        }
        if let Some(network) = network_of(&code, s) {
            if s.connected.as_ref() == Some(&network) && view::joined_states(&s.state) {
                return cmd.reply.ok(json!({}));
            }
            self.cancel_ask();
            return self.start_code_join(CodeJoin::to(network, code), cmd.reply);
        }
        if has_namesake(&code, s) {
            return cmd.reply.err(failed(another_kind(&code.name)));
        }
        if !code.hidden {
            self.cancel_ask();
            self.acting.end_rejoin();
            self.acting.joining = None;
            self.acting.seeking = Some(Seeking {
                code,
                reply: cmd.reply,
                scans_left: SCANS_FOR_A_CODE,
                until: Instant::now() + SEEK_WITHIN,
            });
            return self.scan_quietly(s);
        }
        self.cancel_ask();
        self.start_hidden(
            device,
            code.name,
            code.password.unwrap_or_default(),
            cmd.reply,
        );
    }

    pub(in crate::modules::wifi) fn seek(&mut self, s: &Read, scan_finished: bool) {
        let Some(mut seeking) = self.acting.seeking.take() else {
            return;
        };
        if self.acting.joining.is_some() || self.acting.hidden.is_some() {
            let another = CmdError::new("aborted", JOINED_ANOTHER.into());
            return seeking.reply.err(another);
        }
        if let Some(network) = network_of(&seeking.code, s) {
            return self.start_code_join(CodeJoin::to(network, seeking.code), seeking.reply);
        }
        if OFFLINE.contains(&s.state.as_str()) {
            return seeking.reply.err(failed(WI_FI_OFF.into()));
        }
        if scan_finished {
            seeking.scans_left -= 1;
        }
        if seeking.scans_left == 0 || seeking.until <= Instant::now() {
            let name = &seeking.code.name;
            let text = if has_namesake(&seeking.code, s) {
                another_kind(name)
            } else {
                out_of_range(name)
            };
            return seeking.reply.err(failed(text));
        }
        self.acting.seeking = Some(seeking);
        if scan_finished {
            self.scan_quietly(s);
        }
    }

    pub(in crate::modules::wifi) async fn seek_ran_out(&mut self) {
        let s = view::read(self.objs.as_ref(), &self.signals);
        self.seek(&s, false);
        self.publish().await;
    }

    fn start_code_join(&mut self, code: CodeJoin, reply: Reply) {
        let network = code.network.clone();
        self.acting.begin_joining(&network, None);
        self.acting.code = Some(code.clone());
        self.connect(Act::Code(code), network, reply);
    }

    pub(super) fn code_joined(
        &mut self,
        code: CodeJoin,
        outcome: Result<(), CallError>,
        reply: Reply,
    ) {
        self.acting.code = None;
        let gave = self
            .acting
            .gave
            .take_if(|network| *network == code.network)
            .is_some();
        let joining_another = self
            .acting
            .joining
            .as_ref()
            .is_some_and(|joining| *joining != code.network);
        if !joining_another {
            self.acting.joining = None;
        }
        let Err(error) = outcome else {
            return reply.ok(json!({}));
        };
        let ended = error.short_name();
        if ended == ALREADY_CONNECTED {
            return reply.ok(json!({}));
        }
        if joining_another || (!gave && CALLED_OFF_ENDS.contains(&ended)) {
            return reply.err(CmdError::new("aborted", JOINED_ANOTHER.into()));
        }
        if code.may_replace_the_saved_password(ended, gave) {
            let again = CodeJoin {
                tried_again: true,
                ..code
            };
            return self.start_code_join(again, reply);
        }
        log::info!("wifi: join by code: {error}");
        let text = if gave && WRONG_PASSWORD_ENDS.contains(&ended) {
            code.wrong_password()
        } else {
            code.failure(&error)
        };
        reply.err(failed(text));
    }
}
