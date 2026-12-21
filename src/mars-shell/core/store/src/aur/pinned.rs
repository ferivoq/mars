use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::str;
use std::time::Duration;

use thiserror::Error;

use crate::plan::user_folder;

const AUR_GIT_URL: &str = "https://aur.archlinux.org";
const CLONES_FOLDER: &str = "mars/store/aur";
const GIT: &str = "git";
const GIT_SETTINGS: [&str; 10] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "protocol.allow=never",
    "-c",
    "protocol.https.allow=always",
    "-c",
    "http.lowSpeedLimit=1000",
    "-c",
    "http.lowSpeedTime=20",
];
const FRESH_FOR: Duration = Duration::from_mins(10);
const MOST_TREE_BYTES: u64 = 1024 * 1024;
const MOST_SOURCE_INFO_BYTES: u64 = 1024 * 1024;
const MOST_FILE_BYTES: u64 = 256 * 1024;
const MOST_FILES: usize = 40;
const COMMIT_LENGTH: usize = 40;
const LONGEST_NAME: usize = 128;
const NAME_MARKS: &[u8] = b"@._+";
const BUILD_SCRIPT: &str = "PKGBUILD";
const INSTALL_SCRIPT_SUFFIX: &str = ".install";
const SOURCE_INFO: &str = ".SRCINFO";
const GIT_FOLDER: &str = ".git";
const PART_SUFFIX: &str = ".part";

pub(crate) struct Pinned {
    pub(crate) commit: String,
    folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScriptFile {
    pub(crate) name: String,
    pub(crate) text: String,
}

struct Blob<'a> {
    name: &'a str,
    id: &'a str,
    size: u64,
}

#[derive(Debug, Error)]
pub(crate) enum PinError {
    #[error("{0:?} is not an AUR package name")]
    BadName(String),
    #[error("running git: {0}")]
    Start(#[source] io::Error),
    #[error("git couldn't fetch {base} from the AUR: {said}")]
    Clone { base: String, said: String },
    #[error("git gave {0:?}, not a commit")]
    BadCommit(String),
    #[error("keeping the copy of {base}: {source}")]
    Keep {
        base: String,
        #[source]
        source: io::Error,
    },
}

impl Pinned {
    pub(crate) fn fetched(base: &str) -> Result<Pinned, PinError> {
        if !is_package_name(base) {
            return Err(PinError::BadName(base.to_string()));
        }
        let folder = clone_folder(base);
        if !is_fresh(&folder) {
            cloned_into(base, &folder)?;
        }
        Ok(Pinned {
            commit: head_commit(&folder)?,
            folder,
        })
    }

    pub(crate) fn source_info(&self) -> io::Result<String> {
        let tree = self.tree(&[SOURCE_INFO])?;
        let info = blobs(&tree)
            .find(|blob| blob.name == SOURCE_INFO && blob.size <= MOST_SOURCE_INFO_BYTES)
            .ok_or_else(|| {
                io::Error::other("missing or oversized .SRCINFO in the pinned commit")
            })?;
        String::from_utf8(self.read(&info)?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    pub(crate) fn script(&self) -> io::Result<Vec<ScriptFile>> {
        let tree = self.tree(&[])?;
        let mut entries: Vec<_> = blobs(&tree)
            .filter(|blob| blob.size <= MOST_FILE_BYTES)
            .collect();
        entries.sort_unstable_by_key(|blob| (file_rank(blob.name), blob.name));
        entries.truncate(MOST_FILES);
        let mut files = Vec::new();
        for entry in entries {
            let Ok(text) = String::from_utf8(self.read(&entry)?) else {
                continue;
            };
            if !text.contains('\0') {
                files.push(ScriptFile {
                    name: entry.name.to_owned(),
                    text,
                });
            }
        }
        Ok(files)
    }

    fn tree(&self, paths: &[&str]) -> io::Result<Vec<u8>> {
        let mut git = local_git(&self.folder);
        git.args(["ls-tree", "-z", "-l", &self.commit, "--"])
            .args(paths);
        bounded_output(&mut git, MOST_TREE_BYTES)
    }

    fn read(&self, blob: &Blob<'_>) -> io::Result<Vec<u8>> {
        let mut git = local_git(&self.folder);
        git.args(["cat-file", "blob", blob.id]);
        let bytes = bounded_output(&mut git, blob.size)?;
        if bytes.len() as u64 != blob.size {
            return Err(io::Error::other("incomplete blob in the pinned commit"));
        }
        Ok(bytes)
    }
}

fn blobs(tree: &[u8]) -> impl Iterator<Item = Blob<'_>> {
    tree.split(|&byte| byte == 0).filter_map(|line| {
        let (header, name) = str::from_utf8(line).ok()?.split_once('\t')?;
        let mut fields = header.split_ascii_whitespace();
        if !matches!(fields.next()?, "100644" | "100755") || fields.next()? != "blob" {
            return None;
        }
        let id = fields.next().filter(|id| is_object_id(id))?;
        let size = fields.next()?.parse().ok()?;
        Some(Blob { name, id, size })
    })
}

fn bounded_output(git: &mut Command, limit: u64) -> io::Result<Vec<u8>> {
    use std::io::Read;

    let mut child = git.spawn()?;
    let mut bytes = Vec::new();
    let stdout = child
        .stdout
        .take()
        .expect("local Git always pipes its output");
    let read = stdout.take(limit + 1).read_to_end(&mut bytes);
    let status = child.wait()?;
    if read? as u64 > limit || !status.success() {
        return Err(io::Error::other(
            "couldn't read the pinned Git object within the size limit",
        ));
    }
    Ok(bytes)
}

pub(super) fn clone_folder(base: &str) -> PathBuf {
    user_folder("XDG_CACHE_HOME", ".cache")
        .join(CLONES_FOLDER)
        .join(base)
}

#[must_use]
pub(crate) fn is_package_name(name: &str) -> bool {
    let allowed =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || NAME_MARKS.contains(&byte);
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    name.len() <= LONGEST_NAME
        && first != b'.'
        && allowed(first)
        && bytes.all(|byte| allowed(byte) || byte == b'-')
}

fn is_fresh(folder: &Path) -> bool {
    fs::metadata(folder.join(GIT_FOLDER))
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|cloned| cloned.elapsed().ok())
        .is_some_and(|age| age < FRESH_FOR)
}

fn cloned_into(base: &str, folder: &Path) -> Result<(), PinError> {
    let keep_failed = |source: io::Error| PinError::Keep {
        base: base.to_string(),
        source,
    };
    let mut part = OsString::from(folder.as_os_str());
    part.push(PART_SUFFIX);
    let part = PathBuf::from(part);
    removed_if_present(&part).map_err(keep_failed)?;
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent).map_err(keep_failed)?;
    }
    let output = Command::new(GIT)
        .args(GIT_SETTINGS)
        .args([
            "clone",
            "--depth",
            "1",
            "--no-tags",
            "--no-checkout",
            "--quiet",
            "--",
        ])
        .arg(format!("{AUR_GIT_URL}/{base}.git"))
        .arg(&part)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(PinError::Start)?;
    if !output.status.success() {
        return Err(PinError::Clone {
            base: base.to_string(),
            said: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    removed_if_present(folder).map_err(keep_failed)?;
    fs::rename(&part, folder).map_err(keep_failed)
}

fn removed_if_present(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(super) fn local_git(folder: &Path) -> Command {
    let mut git = Command::new(GIT);
    git.args(["--no-replace-objects", "-C"])
        .arg(folder)
        .env("GIT_DIR", GIT_FOLDER)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    mars_fetch::stop_with_core(&mut git);
    git
}

pub(super) fn is_object_id(id: &str) -> bool {
    id.len() == COMMIT_LENGTH
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn head_commit(folder: &Path) -> Result<String, PinError> {
    let output = local_git(folder)
        .args(["rev-parse", "--verify", "HEAD"])
        .output()
        .map_err(PinError::Start)?;
    let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() && is_object_id(&commit) {
        Ok(commit)
    } else {
        Err(PinError::BadCommit(commit))
    }
}

fn file_rank(name: &str) -> u8 {
    if name == BUILD_SCRIPT {
        0
    } else if name.ends_with(INSTALL_SCRIPT_SUFFIX) {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_the_root_helper_accepts_reach_a_path() {
        assert!(is_package_name("localsend-bin"));
        assert!(is_package_name("gtk+3"));
        assert!(!is_package_name("-rf"));
        assert!(!is_package_name("../etc"));
        assert!(!is_package_name(".."));
        assert!(!is_package_name("Upper"));
        assert!(!is_package_name(""));
        assert!(!is_package_name(&"a".repeat(LONGEST_NAME + 1)));
    }
}
