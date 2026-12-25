use std::env;
use std::io::{BufRead, BufReader};
use std::process::{self, Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use zbus::connection::Builder;
use zbus::{fdo, interface};

use super::*;

type Calls = Arc<Mutex<Vec<String>>>;

struct FakeHostnamed {
    calls: Calls,
    refuses: Option<&'static str>,
}

impl FakeHostnamed {
    fn answer(&self, method: &str, name: &str, may_ask: bool) -> fdo::Result<()> {
        assert!(may_ask);
        if self.refuses == Some(method) {
            return Err(fdo::Error::AccessDenied("not now".to_string()));
        }
        self.calls.lock().unwrap().push(format!("{method} {name}"));
        Ok(())
    }
}

#[interface(name = "org.freedesktop.hostname1")]
impl FakeHostnamed {
    fn set_static_hostname(&self, name: &str, interactive: bool) -> fdo::Result<()> {
        self.answer("static", name, interactive)
    }

    fn set_pretty_hostname(&self, name: &str, interactive: bool) -> fdo::Result<()> {
        self.answer("pretty", name, interactive)
    }
}

struct Bus {
    daemon: Child,
    ours: Connection,
    _theirs: Connection,
    calls: Calls,
}

impl Bus {
    async fn start(refuses: Option<&'static str>) -> Bus {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("dbus-daemon starts");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let calls = Calls::default();
        let fake = FakeHostnamed {
            calls: Arc::clone(&calls),
            refuses,
        };
        let theirs = Builder::address(address.trim())
            .unwrap()
            .serve_at(HOSTNAMED.path, fake)
            .unwrap()
            .name(SERVICE)
            .unwrap()
            .build()
            .await
            .unwrap();
        let ours = Builder::address(address.trim())
            .unwrap()
            .build()
            .await
            .unwrap();
        Bus {
            daemon,
            ours,
            _theirs: theirs,
            calls,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.daemon.kill().unwrap();
        self.daemon.wait().unwrap();
    }
}

fn named(network: &str) -> Names {
    Names {
        network: Some(network.to_string()),
        ..Names::default()
    }
}

#[tokio::test]
async fn a_new_name_sets_the_network_name_first_and_then_the_one_people_see() {
    let bus = Bus::start(None).await;
    set(
        &bus.ours,
        "Alice’s Laptop",
        Some("alices-laptop"),
        &named("mars"),
    )
    .await
    .unwrap();
    assert_eq!(
        bus.calls(),
        ["static alices-laptop", "pretty Alice’s Laptop"]
    );
}

#[tokio::test]
async fn a_network_name_that_stays_the_same_is_not_set_again() {
    let bus = Bus::start(None).await;
    set(&bus.ours, "名前", None, &named("alices-laptop"))
        .await
        .unwrap();
    assert_eq!(bus.calls(), ["pretty 名前"]);
}

#[tokio::test]
async fn a_rename_that_stops_halfway_puts_the_network_name_back() {
    for (before, put_back) in [
        (named("mars"), "static mars"),
        (Names::default(), "static "),
    ] {
        let bus = Bus::start(Some("pretty")).await;
        let refused = set(&bus.ours, "Study", Some("study"), &before).await;
        assert!(refused.unwrap_err().is_denied());
        assert_eq!(bus.calls(), ["static study", put_back]);
    }
}

#[tokio::test]
async fn a_first_step_that_is_refused_changes_nothing() {
    let bus = Bus::start(Some("static")).await;
    let refused = set(&bus.ours, "Study", Some("study"), &named("mars")).await;
    assert!(refused.unwrap_err().is_denied());
    assert!(bus.calls().is_empty());
}

#[test]
fn a_network_name_keeps_only_what_a_network_takes() {
    for (name, network) in [
        ("Alice’s Laptop", Some("alices-laptop")),
        ("  Büro PC (2) ", Some("buro-pc-2")),
        ("Zoë & Ñandú", Some("zoe-nandu")),
        ("Straße_9", Some("strasse-9")),
        ("Office 💻", Some("office")),
        ("İzmir", Some("izmir")),
        ("名前", None),
        ("--", None),
    ] {
        assert_eq!(network_name(name).as_deref(), network, "{name}");
    }
    let long = network_name(&"ab ".repeat(40)).unwrap();
    assert!(long.len() <= LONGEST_NETWORK_NAME && !long.ends_with(DASH));
}

#[test]
fn a_name_is_trimmed_and_an_empty_long_or_odd_one_is_refused() {
    assert_eq!(checked("  Alice’s \t Laptop ").unwrap(), "Alice’s Laptop");
    let longest = "é".repeat(LONGEST_CHARS);
    assert_eq!(checked(&longest).unwrap(), longest);
    for refused in ["", "   ", "bell\u{7}", &"x".repeat(LONGEST_CHARS + 1)] {
        assert_eq!(checked(refused).unwrap_err().code, "bad_request");
    }
}

#[test]
fn the_name_people_gave_wins_over_the_network_one() {
    let root = env::temp_dir().join(format!("about-name-{}", process::id()));
    for (file, text) in [
        (KERNEL_NAME, "from-dhcp\n"),
        (STATIC_NAME, "alices-laptop\n"),
        (
            MACHINE_INFO,
            "CHASSIS=laptop\nPRETTY_HOSTNAME=\"Alice's \\\"big\\\" Laptop\"\n",
        ),
    ] {
        fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        fs::write(root.join(file), text).unwrap();
    }
    let shown = || Names::read(&root).shown();
    assert_eq!(shown().as_deref(), Some("Alice's \"big\" Laptop"));
    fs::write(root.join(MACHINE_INFO), "PRETTY_HOSTNAME=\"\"\n").unwrap();
    assert_eq!(shown().as_deref(), Some("alices-laptop"));
    fs::remove_file(root.join(STATIC_NAME)).unwrap();
    assert_eq!(shown().as_deref(), Some("from-dhcp"));
    fs::remove_dir_all(&root).unwrap();
}
