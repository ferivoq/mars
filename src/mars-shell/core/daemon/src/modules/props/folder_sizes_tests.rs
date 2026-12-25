use std::fmt::Write;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::time;

use super::folder_sizes::{FolderSize, Measuring, WALKS_AT_ONCE, measure};
use super::size_walk::Counts;
use crate::modules::files::trash::{MountTable, mounts};
use crate::util::jobs::{StopFlag, StopOnDrop};

struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let root =
            std::env::temp_dir().join(format!("mars-folder-size-{}-{name}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        fs::create_dir_all(&root).unwrap();
        Tree(fs::canonicalize(root).unwrap())
    }

    fn file(&self, name: &str, bytes: usize) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b'x'; bytes]).unwrap();
        path
    }

    fn table(&self, mounted: &[(&str, &str)]) -> MountTable {
        let mut lines = String::from("22 1 259:2 / / rw shared:1 - ext4 /dev/disk rw\n");
        for (top, file_system) in mounted {
            let top = self.0.join(top);
            writeln!(
                lines,
                "41 22 0:50 / {} rw - {file_system} source rw",
                top.display()
            )
            .unwrap();
        }
        MountTable::new(mounts(lines), Path::new("/nowhere/Trash"))
    }

    fn size(&self, table: &MountTable, name: &str) -> Option<FolderSize> {
        let stop = StopFlag::default();
        measure(table, &self.0.join(name), &Counts::default(), &stop)
    }

    fn measuring(&self, turns: &Arc<Semaphore>, stop: StopFlag) -> Measuring {
        Measuring {
            topic: "props.folder_size/test".to_string(),
            follow: 1,
            folder: self.0.clone(),
            stop,
            turns: Arc::clone(turns),
            growing_in: None,
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::set_permissions(self.0.join("a/closed"), fs::Permissions::from_mode(0o755)).ok();
        fs::remove_dir_all(&self.0).ok();
    }
}

fn whole(bytes: u64) -> FolderSize {
    FolderSize {
        bytes,
        partial: false,
    }
}

fn without_some(bytes: u64) -> FolderSize {
    FolderSize {
        bytes,
        partial: true,
    }
}

#[test]
fn a_hard_linked_file_counts_once_and_a_link_is_not_followed() {
    let tree = Tree::new("links");
    let original = tree.file("a/one", 100);
    tree.file("outside/big", 5000);
    fs::hard_link(original, tree.0.join("a/two")).unwrap();
    symlink("../outside", tree.0.join("a/link")).unwrap();
    let link_itself = "../outside".len() as u64;
    let table = tree.table(&[]);
    assert_eq!(tree.size(&table, "a"), Some(whole(100 + link_itself)));
    assert_eq!(tree.size(&table, "a/link"), None);
    assert_eq!(tree.size(&table, "a/one"), None);
    assert_eq!(tree.size(&table, "gone"), None);
}

#[test]
fn an_unreadable_subfolder_makes_the_size_partial() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let tree = Tree::new("closed");
    tree.file("a/open", 100);
    tree.file("a/closed/hidden", 100);
    fs::set_permissions(tree.0.join("a/closed"), fs::Permissions::from_mode(0o000)).unwrap();
    let table = tree.table(&[]);
    assert_eq!(tree.size(&table, "a"), Some(without_some(100)));
    assert_eq!(tree.size(&table, "a/closed"), None);
}

#[test]
fn a_mount_that_may_hang_is_neither_measured_nor_touched_inside_a_folder() {
    let tree = Tree::new("mounts");
    tree.file("a/file", 100);
    tree.file("a/server/file", 5000);
    let table = tree.table(&[("a/server", "fuse.sshfs")]);
    assert_eq!(tree.size(&table, "a"), Some(without_some(100)));
    assert_eq!(tree.size(&table, "a/server"), None);
    tree.file("b/server/file", 5000);
    let holds_only_a_mount = tree.table(&[("b/server", "fuse.sshfs")]);
    assert_eq!(tree.size(&holds_only_a_mount, "b"), Some(without_some(0)));
    let local = tree.table(&[("a/server", "ext4")]);
    assert_eq!(tree.size(&local, "a/server"), Some(whole(5000)));
}

#[test]
fn an_empty_folder_has_a_size() {
    let tree = Tree::new("empty");
    fs::create_dir(tree.0.join("a")).unwrap();
    assert_eq!(tree.size(&tree.table(&[]), "a"), Some(whole(0)));
}

#[test]
fn a_stopped_measure_reads_nothing() {
    let tree = Tree::new("stopped");
    tree.file("a/file", 100);
    let counts = Counts::default();
    let stop = StopFlag::default();
    stop.set();
    assert_eq!(measure(&tree.table(&[]), &tree.0, &counts, &stop), None);
    assert_eq!(counts.totals().entries(), 0);
}

#[tokio::test]
async fn a_measure_waits_while_two_walks_run() {
    let tree = Tree::new("turns");
    tree.file("a/file", 100);
    let turns = Arc::new(Semaphore::new(WALKS_AT_ONCE));
    let first = Arc::clone(&turns).acquire_owned().await.unwrap();
    let second = Arc::clone(&turns).acquire_owned().await.unwrap();
    let owner = StopOnDrop::default();
    let waiting = tokio::spawn(tree.measuring(&turns, owner.flag()).run());
    time::sleep(Duration::from_millis(300)).await;
    assert_eq!(WALKS_AT_ONCE, 2);
    assert!(!waiting.is_finished());
    drop(first);
    let measured = time::timeout(Duration::from_secs(10), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(measured.size, Some(whole(100)));
    drop(second);
    assert_eq!(turns.available_permits(), WALKS_AT_ONCE);
}

#[tokio::test]
async fn a_measure_passed_by_quickly_never_starts() {
    let tree = Tree::new("passed");
    tree.file("a/file", 100);
    let turns = Arc::new(Semaphore::new(WALKS_AT_ONCE));
    let mut owner = StopOnDrop::default();
    let passing = tokio::spawn(tree.measuring(&turns, owner.flag()).run());
    owner.owns(passing.abort_handle());
    drop(owner);
    assert!(passing.await.is_err_and(|error| error.is_cancelled()));
    assert_eq!(turns.available_permits(), WALKS_AT_ONCE);
}
