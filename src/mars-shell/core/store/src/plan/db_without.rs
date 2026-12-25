use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process;

use mars_pacman::SYNC_FOLDER;

use super::private_sync::LOCAL_FOLDER;

const FOLDER_PREFIX: &str = "without-";
const PROCESSES: &str = "/proc";

pub(super) struct DbWithout {
    folder: PathBuf,
}

impl DbWithout {
    pub(super) fn linked(db_path: &Path, left_out: &[String]) -> io::Result<DbWithout> {
        remove_left_behind(db_path)?;
        let folder = db_path.join(format!("{FOLDER_PREFIX}{}", process::id()));
        let made = DbWithout { folder };
        let local = made.folder.join(LOCAL_FOLDER);
        fs::create_dir_all(&local)?;
        symlink(db_path.join(SYNC_FOLDER), made.folder.join(SYNC_FOLDER))?;
        let left_out: HashSet<&str> = left_out.iter().map(String::as_str).collect();
        for entry in fs::read_dir(db_path.join(LOCAL_FOLDER))? {
            let entry = entry?;
            let name = entry.file_name();
            if !name.to_str().is_some_and(|name| left_out.contains(name)) {
                symlink(entry.path(), local.join(&name))?;
            }
        }
        Ok(made)
    }

    pub(super) fn path(&self) -> &Path {
        &self.folder
    }
}

impl Drop for DbWithout {
    fn drop(&mut self) {
        if let Err(error) = remove_if_there(&self.folder) {
            log::warn!("removing {}: {error}", self.folder.display());
        }
    }
}

fn remove_left_behind(db_path: &Path) -> io::Result<()> {
    for entry in fs::read_dir(db_path)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix(FOLDER_PREFIX))
        else {
            continue;
        };
        if pid == process::id().to_string() || !Path::new(PROCESSES).join(pid).exists() {
            remove_if_there(&entry.path())?;
        }
    }
    Ok(())
}

fn remove_if_there(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn only_the_named_packages_are_left_out_and_nothing_real_is_removed() {
        let db_path = env::temp_dir().join(format!("mars-db-without-{}", process::id()));
        let real = db_path.join(LOCAL_FOLDER);
        for package in ["oldtide-1.0-1", "oldtide-extras-1.0-1", "libtide-1.0-1"] {
            fs::create_dir_all(real.join(package)).unwrap();
            fs::write(real.join(package).join("desc"), "").unwrap();
        }
        let left_behind = db_path.join("without-4194305");
        fs::create_dir(&left_behind).unwrap();
        let without = DbWithout::linked(&db_path, &["oldtide-1.0-1".to_string()]).unwrap();
        assert!(!left_behind.exists());
        let mut left: Vec<String> = fs::read_dir(without.path().join(LOCAL_FOLDER))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["libtide-1.0-1", "oldtide-extras-1.0-1"]);
        let folder = without.path().to_path_buf();
        drop(without);
        assert!(!folder.exists());
        assert!(real.join("libtide-1.0-1/desc").exists());
        assert!(real.join("oldtide-1.0-1/desc").exists());
        fs::remove_dir_all(&db_path).unwrap();
    }
}
