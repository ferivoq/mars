use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::choices::Setting;
use super::known::Known;
use super::options_file::OptionsFile;
use super::tools;
use crate::mailbox::CmdError;

const HELPER: &str = "/usr/lib/mars/root/printing";
const TEST_PAGE: &str = "/usr/share/cups/data/default-testpage.pdf";
const PKEXEC_DISMISSED: [i32; 2] = [126, 127];
const PRINTING: &str = "printing:";

#[derive(Deserialize)]
struct Set {
    printer: String,
    setting: Setting,
    value: String,
}

#[derive(Deserialize)]
struct Named {
    printer: String,
}

#[derive(Deserialize)]
struct Cancelled {
    job: i64,
}

#[derive(Deserialize)]
struct Addressed {
    address: String,
}

#[derive(Debug)]
pub(super) enum Change {
    Choose { queue: String, option: String },
    Local(&'static str, Vec<String>),
    AsAdmin(Vec<String>),
}

fn parsed<T: DeserializeOwned>(args: &Value) -> Result<T, CmdError> {
    T::deserialize(args).map_err(|error| CmdError::bad_request(error.to_string()))
}

fn no_such(thing: &str) -> CmdError {
    CmdError::bad_request(format!("no such {thing}"))
}

impl Change {
    pub(super) fn of(verb: &str, args: &Value, known: &Known) -> Result<Change, CmdError> {
        let printer = |queue: &str| known.printer(queue).ok_or_else(|| no_such("printer"));
        match verb {
            "printers.set" => {
                let set: Set = parsed(args)?;
                let option = printer(&set.printer)?
                    .argument(set.setting, &set.value)
                    .ok_or_else(|| no_such("choice"))?;
                Ok(Change::Choose {
                    queue: set.printer,
                    option,
                })
            }
            "printers.test" => {
                let named: Named = parsed(args)?;
                printer(&named.printer)?;
                let args = vec!["-d".to_string(), named.printer, TEST_PAGE.to_string()];
                Ok(Change::Local("lp", args))
            }
            "printers.cancel" => {
                let cancelled: Cancelled = parsed(args)?;
                if !known.has_job(cancelled.job) {
                    return Err(no_such("job"));
                }
                Ok(Change::Local("cancel", vec![cancelled.job.to_string()]))
            }
            "printers.add" => {
                let addressed: Addressed = parsed(args)?;
                let address = addressed.address.trim().to_string();
                Ok(Change::AsAdmin(vec!["add".to_string(), address]))
            }
            "printers.remove" => {
                let named: Named = parsed(args)?;
                if !printer(&named.printer)?.was_added() {
                    return Err(CmdError::bad_request(
                        "only a printer added by address can be removed".to_string(),
                    ));
                }
                Ok(Change::AsAdmin(vec!["remove".to_string(), named.printer]))
            }
            _ => Err(CmdError::unknown(format!("no command {verb}"))),
        }
    }

    pub(super) async fn make(self, options: &OptionsFile) -> Result<(), CmdError> {
        match self {
            Change::Choose { queue, option } => options.choose(&queue, &option).await,
            Change::Local(program, args) => {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                tools::text(program, &args, tools::LOCAL_WITHIN).await?;
                Ok(())
            }
            Change::AsAdmin(args) => {
                let mut command = vec![HELPER];
                command.extend(args.iter().map(String::as_str));
                let out = tools::output_whenever("pkexec", &command).await?;
                match out.status.code() {
                    Some(0) => Ok(()),
                    Some(code) if PKEXEC_DISMISSED.contains(&code) => {
                        Err(CmdError::canceled("not allowed".to_string()))
                    }
                    _ => {
                        let said = tools::last_line_said("pkexec", &out);
                        let why = said.strip_prefix(PRINTING).map_or(said.as_str(), str::trim);
                        Err(CmdError::new("failed", why.to_string()))
                    }
                }
            }
        }
    }
}
