use std::io;
use std::sync::Arc;

use super::Serving;
use crate::modules::files::Done;
use crate::modules::files::memory::{self, Memory};
use crate::modules::files::mime::MimeDb;
use crate::modules::files::special::SpecialDirsCache;

#[derive(Default, PartialEq, Eq)]
enum KeptIn {
    #[default]
    File,
    MemoryUntilAWriteWorks,
    MemoryAsFileIsUnreadable,
}

#[derive(Default)]
pub(super) struct MemoryWrites {
    pub(super) writing: bool,
    again: bool,
    kept_in: KeptIn,
}

impl MemoryWrites {
    pub(super) fn only_in_memory(&self) -> bool {
        self.kept_in != KeptIn::File
    }
}

impl Serving {
    pub(super) async fn mime(&mut self) -> Arc<MimeDb> {
        if let Some(mime) = &self.mime {
            return Arc::clone(mime);
        }
        let loaded = Arc::new(
            tokio::task::spawn_blocking(MimeDb::load)
                .await
                .unwrap_or_default(),
        );
        self.mime = Some(Arc::clone(&loaded));
        loaded
    }

    pub(super) async fn memory(&mut self) -> &mut Memory {
        if self.memory.is_none() {
            let read = tokio::task::spawn_blocking(|| Memory::read(&memory::file()))
                .await
                .unwrap_or_else(|lost| Err(io::Error::other(lost)));
            if read.is_err() {
                self.memory_writes.kept_in = KeptIn::MemoryAsFileIsUnreadable;
            }
            self.memory = Some(read.unwrap_or_else(|error| {
                log::warn!(
                    "files: couldn't read {}: {error}; it is kept as it is and new choices aren't saved",
                    memory::file().display()
                );
                Memory::default()
            }));
        }
        self.memory.get_or_insert_with(Memory::default)
    }

    pub(super) fn drop_tables(&mut self) {
        self.mime = None;
        if !self.memory_writes.only_in_memory() {
            self.memory = None;
        }
        self.special_dirs = SpecialDirsCache::default();
        self.drop_tables_at = None;
    }

    pub(super) async fn publish_choices(&mut self) {
        let choices = self.memory().await.explorer_choices();
        self.ctx.state(memory::CHOICES_TOPIC, choices);
    }

    pub(super) fn save_memory(&mut self) {
        if self.memory_writes.kept_in == KeptIn::MemoryAsFileIsUnreadable {
            return;
        }
        if self.memory_writes.writing {
            self.memory_writes.again = true;
            return;
        }
        let Some(memory) = &self.memory else {
            return;
        };
        let memory = memory.clone();
        self.memory_writes.writing = true;
        self.jobs.spawn(async move {
            let writing = tokio::task::spawn_blocking(move || memory.write(&memory::file()));
            Done::MemorySaved(
                writing
                    .await
                    .unwrap_or_else(|lost| Err(io::Error::other(lost))),
            )
        });
    }

    pub(super) fn memory_saved(&mut self, written: io::Result<()>) {
        self.memory_writes.kept_in = KeptIn::File;
        if let Err(error) = written {
            self.memory_writes.kept_in = KeptIn::MemoryUntilAWriteWorks;
            log::warn!(
                "files: couldn't write {}: {error}",
                memory::file().display()
            );
        }
        self.memory_writes.writing = false;
        if std::mem::take(&mut self.memory_writes.again) {
            self.save_memory();
        }
    }
}
