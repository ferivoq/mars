use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::time::SystemTime;

use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::Value;
use serde_json::json;

use super::Store;

const CATALOG: &str = "mars/store/catalog-v1.mcat";
const APP: &str = "store.app/org.mozilla.firefox";
const CURL: &str = r#"#!/bin/sh
set -eu
for url; do :; done
case "$url" in
    */catalog-v1.mcat.gz) ;;
    *) exit 6 ;;
esac
while [ "$1" != -o ]; do shift; done
printf . >> "$HOME/downloads"
[ -e "$HOME/reply" ] || exit 6
/usr/bin/cat "$HOME/reply" > "$2"
printf 200
"#;

struct Fixture {
    home: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let target = Path::new(env!("CARGO_TARGET_TMPDIR"));
        fs::create_dir_all(target).unwrap();
        let home = target.join(format!("catalog-{}-{name}", process::id()));
        fs::create_dir(&home).unwrap();
        for folder in ["bin", "pacman/local", "mars/store"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        for (command, source) in [("curl", CURL), ("pacman-conf", "#!/bin/sh\nexit 0\n")] {
            let path = home.join("bin").join(command);
            fs::write(&path, source).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self { home }
    }

    fn store(&self) -> Store {
        let mut store = Store::launched(
            &self.home,
            &[
                ("HOME", &self.home),
                ("PATH", &self.home.join("bin")),
                ("MARS_PREFIX", &self.home),
            ],
        );
        store.call(1, "follow", &json!({}));
        store
    }

    fn serve(&self, bytes: &[u8]) {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(bytes).unwrap();
        fs::write(self.home.join("reply"), gzip.finish().unwrap()).unwrap();
    }

    fn downloads(&self) -> usize {
        fs::read(self.home.join("downloads")).unwrap().len()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.home).unwrap();
    }
}

fn failed(store: &Store) -> Value {
    let state = store.pushed("store", |state| state["catalog"]["failed"] == true);
    assert_eq!(state["catalog"]["refreshing"], false);
    state
}

fn loaded(store: &Store) {
    let state = store.pushed("store", |state| {
        state["catalog"]["ready"] == true && state["catalog"]["refreshing"] == false
    });
    assert_eq!(state["online"], true);
    assert_eq!(state["catalog"]["failed"], false);
    assert_eq!(state["catalog"]["retry_ms"], 0);
}

#[test]
fn first_download_after_reconnecting_fills_open_pages_and_repeats_the_search() {
    let fixture = Fixture::new("reconnect");
    let mut store = fixture.store();
    store.call(
        2,
        "open",
        &json!({"topic": APP, "args": ["org.mozilla.firefox"]}),
    );
    store.call(3, "query", &json!({"gen": 7, "text": "firefox"}));
    store.call(4, "catalog", &json!({}));
    let offline = failed(&store);
    assert_eq!(offline["online"], false);
    assert_eq!(offline["catalog"]["ready"], false);
    assert_eq!(offline["catalog"]["retry_ms"], 3000);
    fixture.serve(&super::catalog_bytes());
    store.call(5, "catalog", &json!({"retry_ms": 3000}));
    loaded(&store);
    let today = store.pushed("store.today", |_| true);
    assert_eq!(today["day"]["app"], "org.mozilla.firefox");
    let page = store.pushed(APP, |page| page["live"] == "failed");
    assert_eq!(page["button"]["label"], "Install");
    let results = store.pushed("store.results", |value| value["gen"] == 7);
    assert_eq!(results["apps"][0]["id"], "org.mozilla.firefox");
    assert_eq!(fixture.downloads(), 2);
    store.finished();
}

#[test]
fn retries_are_shared_bounded_and_leave_manual_retry_available() {
    let fixture = Fixture::new("offline");
    let mut store = fixture.store();
    store.call(2, "catalog", &json!({}));
    assert_eq!(failed(&store)["catalog"]["retry_ms"], 3000);
    store.call(3, "catalog", &json!({"retry_ms": 3000}));
    assert_eq!(failed(&store)["catalog"]["retry_ms"], 15000);
    store.call(4, "catalog", &json!({"retry_ms": 3000}));
    store.call(5, "catalog", &json!({"retry_ms": 15000}));
    assert_eq!(failed(&store)["catalog"]["retry_ms"], 0);
    store.call(6, "catalog", &json!({"retry_ms": 15000}));
    store.call(7, "follow", &json!({}));
    let still_offline = store.pushed("store", |_| true);
    assert_eq!(still_offline["catalog"]["failed"], true);
    assert_eq!(fixture.downloads(), 3);
    fixture.serve(&super::catalog_bytes());
    store.call(8, "catalog", &json!({}));
    loaded(&store);
    assert_eq!(fixture.downloads(), 4);
    store.finished();
}

#[test]
fn a_damaged_download_keeps_the_saved_catalog_and_waits_for_manual_retry() {
    let fixture = Fixture::new("damaged");
    let path = fixture.home.join(CATALOG);
    let saved = super::catalog_bytes();
    fs::write(&path, &saved).unwrap();
    fs::File::open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - super::DAY * 2)
        .unwrap();
    let mut store = fixture.store();
    loaded(&store);
    store.call(
        2,
        "open",
        &json!({"topic": APP, "args": ["org.mozilla.firefox"]}),
    );
    let page = store.pushed(APP, |_| true);
    assert!(page["button"]["disabled"].is_null());
    store.call(3, "catalog", &json!({}));
    let offline = failed(&store);
    assert_eq!(offline["catalog"]["ready"], true);
    assert_eq!(offline["online"], false);
    let page = store.pushed(APP, |_| true);
    assert_eq!(page["button"]["disabled"], "Can't install while offline");
    fixture.serve(b"not a catalog");
    store.call(4, "catalog", &json!({}));
    let state = failed(&store);
    assert_eq!(state["online"], true);
    assert_eq!(state["catalog"]["ready"], true);
    assert_eq!(state["catalog"]["retry_ms"], 0);
    assert_eq!(fs::read(path).unwrap(), saved);
    let page = store.pushed(APP, |_| true);
    assert_eq!(page["button"]["label"], "Install");
    assert!(page["button"]["disabled"].is_null());
    fixture.serve(&saved);
    store.call(5, "catalog", &json!({}));
    loaded(&store);
    assert_eq!(fixture.downloads(), 3);
    store.finished();
}
