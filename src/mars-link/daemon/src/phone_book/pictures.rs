use std::collections::HashSet;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mars_link_core::write_private_atomic;

use crate::hash::hash_of;
use crate::hash::is_hash;

const DIR: &str = "phone-pictures";
const EXTENSION: &str = "jpg";
const MOST_PICTURE_BYTES: usize = 64 * 1024;
const JPEG_START: &[u8] = b"\xff\xd8\xff";
const PRIVATE_DIR: u32 = 0o700;
pub(crate) const ANSWER_LIMIT: Duration = Duration::from_secs(15);
const MOST_WAITING: usize = 64;

#[derive(Clone)]
pub(crate) struct Pictures {
    dir: PathBuf,
}

impl Pictures {
    pub(crate) fn new(state_dir: &Path) -> Self {
        Self {
            dir: state_dir.join(DIR),
        }
    }

    pub(crate) fn path(&self, device: &str, hash: &str) -> PathBuf {
        self.dir.join(device).join(format!("{hash}.{EXTENSION}"))
    }

    pub(crate) fn write(&self, device: &str, hash: &str, jpeg: &[u8]) -> io::Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(PRIVATE_DIR)
            .create(self.dir.join(device))?;
        write_private_atomic(&self.path(device, hash), jpeg)
    }

    pub(crate) fn sweep(&self, device: &str, in_use: &HashSet<String>) {
        let Ok(entries) = fs::read_dir(self.dir.join(device)) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let kept = path
                .extension()
                .is_some_and(|extension| extension == EXTENSION)
                && path
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .is_some_and(|hash| in_use.contains(hash));
            if !kept {
                fs::remove_file(&path).ok();
            }
        }
    }

    pub(crate) fn device_keys(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect()
    }

    pub(crate) fn forget(&self, device: &str) {
        match fs::remove_dir_all(self.dir.join(device)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => log::warn!("a forgotten device's contact pictures stayed: {error}"),
        }
    }
}

pub(crate) fn checked_jpeg(jpeg: &str, hash: &str) -> Option<Vec<u8>> {
    if jpeg.len() > MOST_PICTURE_BYTES.div_ceil(3) * 4 || !is_hash(hash) {
        return None;
    }
    let bytes = STANDARD.decode(jpeg).ok()?;
    let fits = bytes.len() <= MOST_PICTURE_BYTES && bytes.starts_with(JPEG_START);
    (fits && hash_of(&bytes) == hash).then_some(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub(crate) id: String,
    pub(crate) hash: String,
}

struct Asked {
    wanted: Wanted,
    at: Instant,
}

pub(crate) struct Answered {
    pub(crate) taken: bool,
    pub(crate) next: Option<Wanted>,
}

#[derive(Default)]
pub(crate) struct PictureAsks {
    asked: Option<Asked>,
    waiting: VecDeque<Wanted>,
    settled: HashSet<String>,
    retried: HashSet<String>,
}

impl PictureAsks {
    pub(crate) fn want(&mut self, wanted: Wanted, now: Instant) -> Option<Wanted> {
        if !self.knows(&wanted.hash) && self.waiting.len() < MOST_WAITING {
            self.waiting.push_back(wanted);
        }
        self.next(now)
    }

    pub(crate) fn answered(&mut self, hash: &str, now: Instant) -> Answered {
        let asked = self
            .asked
            .as_ref()
            .is_some_and(|asked| asked.wanted.hash == hash);
        let waiting = self.waiting.iter().any(|waiting| waiting.hash == hash);
        if !asked && !waiting {
            return Answered {
                taken: false,
                next: None,
            };
        }
        self.settled.insert(hash.to_owned());
        if asked {
            self.asked = None;
        }
        self.waiting.retain(|waiting| waiting.hash != hash);
        Answered {
            taken: true,
            next: self.next(now),
        }
    }

    pub(crate) fn overdue(&mut self, now: Instant) -> Option<Wanted> {
        let late = self
            .asked
            .take_if(|asked| now.duration_since(asked.at) >= ANSWER_LIMIT)?;
        if self.retried.insert(late.wanted.hash.clone()) {
            self.waiting.push_back(late.wanted);
        } else {
            self.settled.insert(late.wanted.hash);
        }
        self.next(now)
    }

    fn knows(&self, hash: &str) -> bool {
        self.settled.contains(hash)
            || self
                .asked
                .as_ref()
                .is_some_and(|asked| asked.wanted.hash == hash)
            || self.waiting.iter().any(|waiting| waiting.hash == hash)
    }

    fn next(&mut self, now: Instant) -> Option<Wanted> {
        if self.asked.is_some() {
            return None;
        }
        let wanted = self.waiting.pop_front()?;
        self.asked = Some(Asked {
            wanted: wanted.clone(),
            at: now,
        });
        Some(wanted)
    }
}
