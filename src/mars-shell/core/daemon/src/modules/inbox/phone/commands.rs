use serde_json::json;

use super::super::Reader;
use super::super::acting::{Acted, Request};
use super::super::commands::arg;
use crate::mailbox::{Cmd, CmdError};
use crate::util::phone_number;

pub(in super::super) const PHONE_VERBS: [&str; 3] = [
    "inbox.phone_number",
    "inbox.call_number",
    "inbox.calls_seen",
];

fn no_phone() -> CmdError {
    CmdError::unavailable("no linked phone can place calls".into())
}

impl Reader {
    pub(in super::super) fn phone_command(&mut self, cmd: Cmd) {
        if cmd.verb == "inbox.phone_number" {
            return self.phone_number(cmd);
        }
        if let Err(refused) = self.ctx.acting() {
            return cmd.reply.err(refused);
        }
        match self.phone_request(&cmd) {
            Ok(request) => self.send_request(request, cmd.reply),
            Err(refusal) => cmd.reply.err(refusal),
        }
    }

    fn phone_number(&self, cmd: Cmd) {
        let Some(parsed) = phone_number::parse(&arg(&cmd, "text")) else {
            return cmd
                .reply
                .err(CmdError::bad_request("text: not a phone number".into()));
        };
        let read = json!({"number": parsed.number, "shown": parsed.shown});
        let Some(service) = self.phone.service().map(String::from) else {
            return cmd.reply.ok(read);
        };
        let request = Request {
            service,
            method: "NameFor",
            args: vec![parsed.number.into()],
            acted: Acted::NumberRead(read),
        };
        self.send_request(request, cmd.reply);
    }

    fn phone_request(&self, cmd: &Cmd) -> Result<Request, CmdError> {
        let service = self.phone.service().ok_or_else(no_phone)?.to_string();
        let (method, args) = match cmd.verb.as_str() {
            "inbox.call_number" => {
                if !self.phone.on() {
                    return Err(no_phone());
                }
                let number = phone_number::parse(&arg(cmd, "number"))
                    .ok_or_else(|| CmdError::bad_request("number: not a phone number".into()))?;
                ("Dial", vec![number.number.into(), arg(cmd, "sim").into()])
            }
            "inbox.calls_seen" => ("CallsSeen", Vec::new()),
            other => return Err(CmdError::unknown(format!("no command {other}"))),
        };
        Ok(Request {
            service,
            method,
            args,
            acted: Acted::Done,
        })
    }
}
