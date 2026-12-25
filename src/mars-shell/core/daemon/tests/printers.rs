#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process;
use std::thread;

use common::{Core, LONG_WAIT, remove_dir_if_present, until};
use mars_core_proto::Role;
use mars_core_proto::client::Client;
use mars_core_proto::mirror::Mirror;
use serde_json::{Value, json};

const TOPIC: &str = "printers";
const USER: &str = "alice";

const LPSTAT: &str = r#"
echo "Study_Printer network none dnssd://Study%20Printer._ipps._tcp.local/"
echo "Office permanent ipp://localhost/printers/Office ipps://office.example:631/ipp/print"
"#;

const LPOPTIONS: &str = r#"
case "$3" in
-l)
    echo "PageSize/Media Size: *A4 Env10 Letter"
    echo "Duplex/Duplex: None *DuplexNoTumble"
    echo "ColorModel/Output Mode: FastGray *Gray RGB"
    ;;
-o)
    sleep 0.3
    echo "saved $4" >> "$heard"
    ;;
esac
"#;

const IPPTOOL: &str = r#"
uri=$(eval echo \${$(($# - 1))})
file=$(eval echo \${$#})
printf '[\n{\n"group-tag": "operation-attributes-tag",\n"attributes-charset": "utf-8"\n},\n{\n'
case "$file" in
*jobs.test)
    cat <<'END'
        "group-tag": "job-attributes-tag",
        "job-printer-uri": "ipp://localhost/printers/Office",
        "job-originating-user-name": "alice",
        "job-name": "Lease, [draft].pdf",
        "job-id": 7,
        "job-state": 9
        "job-printer-uri": "ipp://localhost/printers/Study_Printer",
        "job-originating-user-name": "bob",
        "job-id": 8,
        "job-state": 5
END
    ;;
*)
    echo '"group-tag": "printer-attributes-tag",'
    case "$uri" in
    ipp://localhost/printers/Office) echo '"device-uri": "ipps://office.example:631/ipp/print"' ;;
    ipp://localhost/printers/*)
        echo '"printer-info": "Study [3A], upstairs",'
        echo '"device-uri": "ipp://localhost:60000/ipp/print"'
        ;;
    ipps://office.example*) exit 1 ;;
    *)
        cat <<'END'
        "printer-state": 3,
        "printer-state-reasons": [
            "toner-low-report",
            "media-empty-error"
        ],
        "marker-names": [
            "Black, high yield",
            "Waste"
        ],
        "marker-types": [
            "toner",
            "waste-toner"
        ],
        "marker-levels": [40,5]
END
        ;;
    esac
    ;;
esac
printf '}\n]\n'
"#;

struct Machine {
    root: PathBuf,
}

impl Machine {
    fn new(case: &str) -> Machine {
        let root = env::temp_dir().join(format!("mars-core-printers-{case}-{}", process::id()));
        remove_dir_if_present(&root);
        fs::create_dir_all(&root).unwrap();
        let machine = Machine { root };
        machine.stands_in("lpstat", LPSTAT);
        machine.stands_in("lpoptions", LPOPTIONS);
        machine.stands_in("ipptool", IPPTOOL);
        machine.stands_in("lp", "");
        machine.stands_in("cancel", "");
        machine
    }

    fn stands_in(&self, name: &str, script: &str) {
        let path = self.root.join(name);
        let heard = self.root.join("heard");
        let text = format!(
            "#!/bin/sh\nheard={}\necho \"{name} $*\" >> \"$heard\"\n{script}",
            heard.display()
        );
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn core(&self, extra: &[&str]) -> Core {
        let mut args = vec!["--modules", "printers"];
        args.extend_from_slice(extra);
        let path = format!("{}:{}", self.root.display(), env::var("PATH").unwrap());
        Core::start_with(&args, &[("PATH", &path), ("USER", USER)])
    }

    fn heard(&self, program: &str) -> Vec<String> {
        fs::read_to_string(self.root.join("heard"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.split(' ').next() == Some(program))
            .map(str::to_string)
            .collect()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        remove_dir_if_present(&self.root);
    }
}

struct Follower {
    client: Client,
    mirror: Mirror,
}

impl Follower {
    fn of(core: &Core) -> Follower {
        let mut client = core.client(Role::Ctl);
        client.sub(&[TOPIC]).unwrap().unwrap();
        Follower {
            client,
            mirror: Mirror::new(),
        }
    }

    fn state_when(&mut self, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            if let Some(state) = self.mirror.get(TOPIC)
                && wanted(state)
            {
                return state.clone();
            }
            let msg = until(&mut self.client, LONG_WAIT, |_| true);
            self.mirror.apply(&msg).ok();
        }
    }
}

fn is_read(state: &Value) -> bool {
    state["printers"][0]["way"] == "usb" && state["printers"][1]["status"] == "Not answering"
}

#[test]
fn following_tells_each_printer_and_which_one_was_last_used() {
    let machine = Machine::new("read");
    let core = machine.core(&["--observe"]);

    let state = Follower::of(&core).state_when(is_read);

    let study = &state["printers"][0];
    assert_eq!(study["name"], "Study [3A], upstairs");
    assert_eq!(study["status"], "Out of paper");
    assert_eq!(study["look"], "laser");
    assert_eq!(
        study["supplies"],
        json!([{"name": "Black, high yield", "colour": "", "percent": 40, "low": false}])
    );
    assert_eq!(study["paper"]["chosen"], "A4");
    assert_eq!(
        study["paper"]["offered"],
        json!([["A4", "A4"], ["Letter", "Letter"]])
    );
    assert_eq!(
        study["colour"],
        json!({"chosen": "Gray", "offered": [["Colour", "RGB"], ["Black and white", "Gray"]]})
    );
    assert_eq!(state["printers"][1]["way"], "added");
    assert_eq!(state["active"], "Office");
    assert_eq!(state["why"], "last");
    assert_eq!(state["jobs"], json!([]));
}

#[test]
fn a_setting_goes_to_the_printers_own_options() {
    let machine = Machine::new("set");
    let core = machine.core(&[]);
    Follower::of(&core).state_when(is_read);

    core.client(Role::Ctl)
        .call(
            "printers.set",
            json!({"printer": "Study_Printer", "setting": "sides", "value": "None"}),
        )
        .unwrap()
        .unwrap();

    let set = "lpoptions -p Study_Printer -o Duplex=None".to_string();
    assert!(machine.heard("lpoptions").contains(&set));
}

#[test]
fn only_what_the_printer_offers_and_what_is_there_can_be_asked_for() {
    let machine = Machine::new("refused");
    let core = machine.core(&[]);
    Follower::of(&core).state_when(is_read);
    let mut client = core.client(Role::Ctl);

    let asked = [
        (
            "printers.set",
            json!({"printer": "Study_Printer", "setting": "paper", "value": "A9 -o x=y"}),
        ),
        ("printers.test", json!({"printer": "-E"})),
        ("printers.cancel", json!({"job": 7})),
        ("printers.remove", json!({"printer": "Study_Printer"})),
    ];
    for (verb, args) in asked {
        let refused = client.call(verb, args).unwrap().unwrap_err();
        assert_eq!(refused.code, "bad_request", "{verb}");
    }

    assert!(machine.heard("lp").is_empty());
    assert!(machine.heard("cancel").is_empty());
}

#[test]
fn an_observing_core_changes_nothing() {
    let machine = Machine::new("observe");
    let core = machine.core(&["--observe"]);
    Follower::of(&core).state_when(is_read);

    let refused = core
        .client(Role::Ctl)
        .call("printers.test", json!({"printer": "Office"}))
        .unwrap()
        .unwrap_err();

    assert_eq!(refused.code, "denied");
    assert!(machine.heard("lp").is_empty());
}

#[test]
fn settings_picked_together_are_saved_one_after_the_other() {
    let machine = Machine::new("together");
    let core = machine.core(&[]);
    Follower::of(&core).state_when(is_read);

    thread::scope(|scope| {
        for (setting, value) in [("sides", "None"), ("paper", "Letter")] {
            let mut client = core.client(Role::Ctl);
            scope.spawn(move || {
                let args = json!({"printer": "Study_Printer", "setting": setting, "value": value});
                client.call("printers.set", args).unwrap().unwrap();
            });
        }
    });

    let heard = fs::read_to_string(machine.root.join("heard")).unwrap();
    let writes: Vec<bool> = heard
        .lines()
        .filter_map(|line| match line {
            line if line.starts_with("saved ") => Some(true),
            line if line.contains(" -o ") => Some(false),
            _ => None,
        })
        .collect();
    assert_eq!(writes, [false, true, false, true]);
}

#[test]
fn a_queue_cups_stopped_is_paused_though_its_printer_is_ready() {
    let machine = Machine::new("stopped");
    machine.stands_in(
        "lpstat",
        r#"echo "Office permanent ipp://localhost/printers/Office""#,
    );
    machine.stands_in(
        "ipptool",
        r#"
case "$*" in
*jobs.test) ;;
*ipps://*) echo '"printer-state": 3' ;;
*) printf '"printer-state": 5,\n"device-uri": "ipps://office.example/ipp/print"\n' ;;
esac
"#,
    );
    let core = machine.core(&["--observe"]);

    let state = Follower::of(&core).state_when(|state| {
        state["printers"][0]["status"]
            .as_str()
            .is_some_and(|status| !status.is_empty())
    });

    assert_eq!(state["printers"][0]["status"], "Paused");
    assert_eq!(state["printers"][0]["attention"], true);
}

#[test]
fn a_scheduler_that_doesnt_answer_is_told_apart_from_no_printers() {
    let machine = Machine::new("silent");
    machine.stands_in("lpstat", "");
    machine.stands_in("ipptool", "echo 'Unable to connect' >&2; exit 1");
    let core = machine.core(&["--observe"]);

    let state = Follower::of(&core).state_when(|state| state["read"] == true);

    assert_eq!(state["unavailable"], "Unable to connect");
}

#[test]
fn adding_tells_a_dismissed_password_from_the_helpers_refusal() {
    let machine = Machine::new("add");
    let core = machine.core(&[]);
    let mut client = core.client(Role::Ctl);
    let mut add = |answer: &str| {
        machine.stands_in("pkexec", answer);
        client
            .call("printers.add", json!({"address": " printer.example.org "}))
            .unwrap()
    };

    assert!(add("exit 0").is_ok());
    assert_eq!(add("exit 126").unwrap_err().code, "canceled");
    let refused = add("echo 'printing: No printer answered' >&2; exit 3").unwrap_err();
    assert_eq!(refused.code, "failed");
    assert_eq!(refused.msg, "No printer answered");
    assert_eq!(
        machine.heard("pkexec")[0],
        "pkexec /usr/lib/mars/root/printing add printer.example.org"
    );
}
