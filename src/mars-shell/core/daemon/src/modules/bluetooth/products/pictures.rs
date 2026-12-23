use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use mars_fetch::download;
use serde::Deserialize;
use tokio::sync::oneshot;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

use super::catalogue::{Category, OwnPictures, Product};
use super::colours::Art;
use crate::modules::activity;
use crate::util::online;
use crate::util::recently_used;
use crate::util::xdg;

pub(crate) const FETCHING_SWITCH: &str = "bluetooth-pictures";
const SHIPPED_FOLDER: &str = "data/devices";
const GENERIC_FOLDER: &str = "generic";
const SOURCE_FILE: &str = "source.json";
const CACHE_FOLDER: &str = "mars/devices";
const STILL: &str = "still.webp";
const INTRO: &str = "intro.avif";
const ARRIVING_SUFFIX: &str = "arriving";

static DOWNLOADS: AtomicU64 = AtomicU64::new(0);
const MOST_PICTURE_BYTES: u64 = 2 * 1024 * 1024;
const COMMIT_HEX_DIGITS: usize = 40;
const STILL_WAITS_FOR_INTRO: Duration = Duration::from_secs(1);
const SHORTEST_RETRY: Duration = Duration::from_secs(30);
const LONGEST_RETRY: Duration = Duration::from_hours(1);

#[derive(Debug, Deserialize)]
struct Source {
    repo: String,
    commit: String,
}

impl Source {
    fn read(file: &Path) -> Option<Source> {
        let text = fs::read(file)
            .inspect_err(|error| log::info!("bluetooth: {}: {error}", file.display()))
            .ok()?;
        let source: Source = serde_json::from_slice(&text)
            .inspect_err(|error| log::warn!("bluetooth: {}: {error}", file.display()))
            .ok()?;
        source.is_pinned().then_some(source)
    }

    fn is_pinned(&self) -> bool {
        let named = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        let repo_named = matches!(self.repo.split_once('/'), Some((owner, name)) if named(owner) && named(name) && !name.contains('/'));
        let commit_whole = self.commit.len() == COMMIT_HEX_DIGITS
            && self.commit.chars().all(|c| c.is_ascii_hexdigit());
        repo_named && commit_whole
    }

    fn url(&self, folder: &str, file: &str) -> String {
        format!(
            "https://raw.githubusercontent.com/{}/{}/art/{folder}/{file}",
            self.repo, self.commit
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Still,
    StillAndIntro,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Parts {
    still: bool,
    intro: bool,
}

const ONLY_STILL: Parts = Parts {
    still: true,
    intro: false,
};
const ONLY_INTRO: Parts = Parts {
    still: false,
    intro: true,
};

impl Parts {
    fn wanted_of(product: &Product, wanted: Wanted) -> Parts {
        Parts {
            still: product.own_pictures != OwnPictures::None,
            intro: product.own_pictures == OwnPictures::StillAndIntro
                && wanted == Wanted::StillAndIntro,
        }
    }

    fn without(self, have: Parts) -> Parts {
        Parts {
            still: self.still && !have.still,
            intro: self.intro && !have.intro,
        }
    }

    fn and(self, more: Parts) -> Parts {
        Parts {
            still: self.still || more.still,
            intro: self.intro || more.intro,
        }
    }

    fn any(self) -> bool {
        self.still || self.intro
    }
}

#[derive(Default)]
struct Progress {
    have: Parts,
    arriving: Parts,
    failed: Option<Failure>,
}

#[derive(Clone, Copy)]
struct Failure {
    at: Instant,
    retry_after: Duration,
}

impl Failure {
    fn after(earlier: Option<Failure>, at: Instant) -> Failure {
        let retry_after = earlier.map_or(SHORTEST_RETRY, |earlier| {
            (earlier.retry_after * 2).min(LONGEST_RETRY)
        });
        Failure { at, retry_after }
    }

    fn holds_back(self, now: Instant) -> bool {
        now < self.at + self.retry_after
    }
}

pub(crate) struct Pictures {
    shipped: PathBuf,
    source: Option<Source>,
    cache: PathBuf,
    folders: HashMap<String, Progress>,
    listening: bool,
    news: JoinSet<News>,
}

enum News {
    Fetched {
        folder: String,
        part: Parts,
        arrived: bool,
    },
    CameOnline,
}

impl Pictures {
    #[must_use]
    pub(crate) fn shipped_with_mars() -> Pictures {
        Pictures::at(
            &mars_prefix::share().join(SHIPPED_FOLDER),
            &xdg::cache().join(CACHE_FOLDER),
        )
    }

    #[must_use]
    pub(crate) fn at(shipped: &Path, cache_root: &Path) -> Pictures {
        let source = Source::read(&shipped.join(SOURCE_FILE));
        let cache = match &source {
            Some(source) => cache_root.join(&source.commit),
            None => cache_root.to_path_buf(),
        };
        Pictures {
            shipped: shipped.to_path_buf(),
            source,
            cache,
            folders: HashMap::new(),
            listening: false,
            news: JoinSet::new(),
        }
    }

    #[must_use]
    pub(crate) fn path_for(&self, art: Art<'_>) -> PathBuf {
        if self.have(art).still {
            return self.kept(&art.folder(), STILL);
        }
        self.generic(art.product.category)
    }

    #[must_use]
    pub(crate) fn intro_for(&self, art: Art<'_>) -> Option<PathBuf> {
        let have = self.have(art);
        (have.still && have.intro).then(|| self.kept(&art.folder(), INTRO))
    }

    #[must_use]
    pub(crate) fn arriving(&self, art: Art<'_>) -> bool {
        self.folders
            .get(&art.folder())
            .is_some_and(|progress| progress.arriving.any())
    }

    #[must_use]
    pub(crate) fn generic(&self, category: Category) -> PathBuf {
        self.shipped
            .join(GENERIC_FOLDER)
            .join(format!("{}.webp", category.shape()))
    }

    pub(crate) fn want(&mut self, art: Art<'_>, wanted: Wanted, now: Instant) {
        let wanted = Parts::wanted_of(art.product, wanted);
        if !wanted.any() {
            return;
        }
        let folder = art.folder();
        let progress = self.folders.entry(folder.clone()).or_default();
        let asked = wanted.without(progress.have.and(progress.arriving));
        if progress.failed.is_some_and(|failed| failed.holds_back(now)) {
            return;
        }
        progress.arriving = progress.arriving.and(asked);
        let (intro_ended, intro_end) = oneshot::channel();
        if asked.intro {
            let job = self.job(&folder, INTRO);
            self.fetch(&folder, ONLY_INTRO, async move {
                let arrived = fetched(job).await;
                intro_ended.send(()).ok();
                arrived
            });
        }
        if asked.still {
            let job = self.job(&folder, STILL);
            self.fetch(&folder, ONLY_STILL, async move {
                let arrived = fetched(job).await;
                timeout(STILL_WAITS_FOR_INTRO, intro_end).await.ok();
                arrived
            });
        }
    }

    fn fetch(
        &mut self,
        folder: &str,
        part: Parts,
        arrival: impl Future<Output = bool> + Send + 'static,
    ) {
        let folder = folder.to_string();
        self.news.spawn(async move {
            News::Fetched {
                folder,
                part,
                arrived: arrival.await,
            }
        });
    }

    pub(crate) fn seen_again(&mut self, art: Art<'_>) {
        if let Some(progress) = self.folders.get_mut(&art.folder()) {
            progress.retry_soon();
        }
    }

    pub(crate) fn all_seen_again(&mut self) {
        self.folders.values_mut().for_each(Progress::retry_soon);
    }

    pub(crate) async fn changed(&mut self) -> Option<()> {
        match self.news.join_next().await? {
            Ok(News::Fetched {
                folder,
                part,
                arrived,
            }) => self.settle(folder, part, arrived, Instant::now()),
            Ok(News::CameOnline) => {
                self.listening = false;
                for progress in self.folders.values_mut() {
                    progress.failed = None;
                }
            }
            Err(error) => log::warn!("bluetooth: a picture download stopped: {error}"),
        }
        Some(())
    }

    fn settle(&mut self, folder: String, part: Parts, arrived: bool, now: Instant) {
        let progress = self.folders.entry(folder).or_default();
        progress.arriving = progress.arriving.without(part);
        if arrived {
            progress.have = progress.have.and(part);
            return;
        }
        progress.failed = Some(Failure::after(progress.failed, now));
        if !self.listening {
            self.listening = true;
            self.news.spawn(async {
                online::came_online().await;
                News::CameOnline
            });
        }
    }

    fn have(&self, art: Art<'_>) -> Parts {
        self.folders
            .get(&art.folder())
            .map(|progress| progress.have)
            .unwrap_or_default()
    }

    fn kept(&self, folder: &str, file: &str) -> PathBuf {
        self.cache.join(folder).join(file)
    }

    fn job(&self, folder: &str, file: &str) -> Job {
        Job {
            url: self.source.as_ref().map(|source| source.url(folder, file)),
            into: self.kept(folder, file),
        }
    }
}

impl Progress {
    fn retry_soon(&mut self) {
        if let Some(failed) = &mut self.failed {
            failed.retry_after = SHORTEST_RETRY;
        }
    }
}

struct Job {
    url: Option<String>,
    into: PathBuf,
}

async fn fetched(Job { url, into }: Job) -> bool {
    let kept = into.clone();
    let (already_kept, may_fetch) = tokio::task::spawn_blocking(move || {
        let already_kept = kept.is_file();
        if already_kept && !recently_used::touched(&kept) {
            log::debug!("bluetooth: couldn't mark {} as used", kept.display());
        }
        (
            already_kept,
            !activity::module_switched_off(FETCHING_SWITCH),
        )
    })
    .await
    .unwrap_or((false, false));
    already_kept
        || match url.filter(|_| may_fetch) {
            Some(url) => downloaded_into(&url, &into).await,
            None => false,
        }
}

async fn downloaded_into(url: &str, into: &Path) -> bool {
    let Some(parent) = into.parent() else {
        return false;
    };
    let download = DOWNLOADS.fetch_add(1, Ordering::Relaxed);
    let arriving = into.with_extension(format!(
        "{ARRIVING_SUFFIX}-{}-{download}",
        std::process::id()
    ));
    let arrived = tokio::fs::create_dir_all(parent).await.is_ok()
        && download::downloaded(url, &arriving, MOST_PICTURE_BYTES)
            .await
            .is_ok()
        && tokio::fs::rename(&arriving, into).await.is_ok();
    if !arrived && tokio::fs::remove_file(&arriving).await.is_err() {
        log::debug!(
            "bluetooth: no partial picture to remove at {}",
            arriving.display()
        );
    }
    arrived
}
