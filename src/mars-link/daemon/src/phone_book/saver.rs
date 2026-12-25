use std::collections::HashMap;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use mars_link_core::lock;
use tokio::sync::mpsc;
use tokio::sync::watch;
use tokio::time::Duration;
use tokio::time::Instant;
use tokio::time::sleep_until;

use super::book::DeviceBook;
use super::books::Books;
use super::pages::is_id;
use super::pictures::Pictures;
use crate::state_files::read_json;
use crate::state_files::write_private_json;

const DIR: &str = "phone-book";
const EXTENSION: &str = "json";
const PICTURES_TOLD_TOGETHER: Duration = Duration::from_secs(1);

pub(crate) enum Save {
    Book(String),
    Picture {
        device: String,
        hash: String,
        jpeg: Vec<u8>,
    },
    Sweep(String),
    Forget(String),
    Prune(HashSet<String>),
}

#[derive(Clone)]
pub(crate) struct Disk {
    dir: PathBuf,
    pub(crate) pictures: Pictures,
}

impl Disk {
    pub(crate) fn new(state_dir: &Path) -> Self {
        Self {
            dir: state_dir.join(DIR),
            pictures: Pictures::new(state_dir),
        }
    }

    fn book_file(&self, device: &str) -> PathBuf {
        self.dir.join(format!("{device}.{EXTENSION}"))
    }

    pub(crate) fn load(&self) -> HashMap<String, DeviceBook> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return HashMap::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path
                    .extension()
                    .is_none_or(|extension| extension != EXTENSION)
                {
                    return None;
                }
                let device = path.file_stem()?.to_str().filter(|key| is_file_key(key))?;
                let book = read_json::<DeviceBook>(&path)
                    .inspect_err(|error| log::warn!("a phone book could not be read: {error}"))
                    .ok()
                    .flatten()?;
                Some((device.to_owned(), book))
            })
            .collect()
    }

    fn forget(&self, device: &str) {
        match fs::remove_file(self.book_file(device)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => log::warn!("a forgotten device's phone book stayed: {error}"),
        }
        self.pictures.forget(device);
    }

    fn prune(&self, paired: &HashSet<String>) {
        for key in self.book_keys() {
            if !paired.contains(&key) {
                self.forget(&key);
            }
        }
        for key in self.pictures.device_keys() {
            if !paired.contains(&key) {
                self.pictures.forget(&key);
            }
        }
    }

    fn book_keys(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path
                    .extension()
                    .is_none_or(|extension| extension != EXTENSION)
                {
                    return None;
                }
                path.file_stem()?
                    .to_str()
                    .filter(|key| is_file_key(key))
                    .map(str::to_owned)
            })
            .collect()
    }
}

pub(crate) fn is_file_key(device: &str) -> bool {
    is_id(device)
        && device
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub(crate) async fn run(
    disk: Disk,
    books: Arc<Mutex<Books>>,
    changes: Arc<watch::Sender<u64>>,
    mut saves: mpsc::UnboundedReceiver<Save>,
) {
    let mut told_at: Option<Instant> = None;
    loop {
        let first = tokio::select! {
            save = saves.recv() => match save {
                Some(save) => save,
                None => return,
            },
            () = sleep_until(told_at.unwrap_or_else(Instant::now)), if told_at.is_some() => {
                told_at = None;
                lock(&books).picture_written();
                changes.send_modify(|generation| *generation += 1);
                continue;
            }
        };
        let mut batch = vec![first];
        while let Ok(more) = saves.try_recv() {
            batch.push(more);
        }
        let disk = disk.clone();
        let held = Arc::clone(&books);
        let written = tokio::task::spawn_blocking(move || write_batch(&disk, &held, batch)).await;
        if written.is_ok_and(|pictures| pictures > 0) {
            told_at.get_or_insert_with(|| Instant::now() + PICTURES_TOLD_TOGETHER);
        }
    }
}

pub(super) fn write_batch(disk: &Disk, books: &Mutex<Books>, batch: Vec<Save>) -> usize {
    let mut written_books: Vec<String> = Vec::new();
    let mut pictures = 0;
    for save in batch {
        match save {
            Save::Book(device) if !written_books.contains(&device) => {
                write_book(disk, books, &device);
                written_books.push(device);
            }
            Save::Book(_) => {}
            Save::Picture { device, hash, jpeg } => {
                if !lock(books).picture_wanted(&device, &hash) {
                    continue;
                }
                match disk.pictures.write(&device, &hash, &jpeg) {
                    Ok(()) => pictures += 1,
                    Err(error) => log::warn!("a contact picture could not be saved: {error}"),
                }
            }
            Save::Sweep(device) => {
                let in_use = lock(books).device(&device).map(DeviceBook::pictures_in_use);
                if let Some(in_use) = in_use {
                    disk.pictures.sweep(&device, &in_use);
                }
            }
            Save::Forget(device) => {
                written_books.retain(|written| written != &device);
                disk.forget(&device);
            }
            Save::Prune(paired) => disk.prune(&paired),
        }
    }
    pictures
}

fn write_book(disk: &Disk, books: &Mutex<Books>, device: &str) {
    if !is_file_key(device) {
        return;
    }
    let Some(book) = lock(books).device(device).cloned() else {
        return;
    };
    if let Err(error) = write_private_json(&disk.book_file(device), &book) {
        log::warn!("a phone book could not be saved: {error}");
    }
}
