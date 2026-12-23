use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use mars_fetch::download;
use serde::Deserialize;
use tokio::task::JoinSet;

use super::catalogue::{Category, Product};
use crate::modules::activity;
use crate::util::recently_used;
use crate::util::xdg;

pub(crate) const FETCHING_SWITCH: &str = "bluetooth-pictures";
const SHIPPED_FOLDER: &str = "data/devices";
const GENERIC_FOLDER: &str = "generic";
const SOURCE_FILE: &str = "source.json";
const CACHE_FOLDER: &str = "mars/devices";
const STILL: &str = "still.webp";
const ARRIVING_SUFFIX: &str = "arriving";

static DOWNLOADS: AtomicU64 = AtomicU64::new(0);
const MOST_PICTURE_BYTES: u64 = 2 * 1024 * 1024;
const COMMIT_HEX_DIGITS: usize = 40;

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

    fn still_url(&self, product_id: &str) -> String {
        format!(
            "https://raw.githubusercontent.com/{}/{}/art/{product_id}/{STILL}",
            self.repo, self.commit
        )
    }
}

pub(crate) struct Pictures {
    shipped: PathBuf,
    source: Option<Source>,
    cache: PathBuf,
    ready: HashSet<String>,
    asked: HashSet<String>,
    fetching: JoinSet<Fetched>,
}

pub(crate) struct Fetched {
    product_id: String,
    arrived: bool,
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
            ready: HashSet::new(),
            asked: HashSet::new(),
            fetching: JoinSet::new(),
        }
    }

    #[must_use]
    pub(crate) fn path_for(&self, product: &Product) -> PathBuf {
        if self.ready.contains(&product.id) {
            return self.still(&product.id);
        }
        self.generic(product.category)
    }

    #[must_use]
    pub(crate) fn generic(&self, category: Category) -> PathBuf {
        self.shipped
            .join(GENERIC_FOLDER)
            .join(format!("{}.webp", category.shape()))
    }

    pub(crate) fn want(&mut self, product: &Product) {
        if !product.own_picture || !self.asked.insert(product.id.clone()) {
            return;
        }
        let still = self.still(&product.id);
        let url = self
            .source
            .as_ref()
            .map(|source| source.still_url(&product.id));
        let product_id = product.id.clone();
        self.fetching
            .spawn(async move { fetched(product_id, url, still).await });
    }

    pub(crate) async fn next_fetched(&mut self) -> Option<()> {
        let fetched = self.fetching.join_next().await?;
        match fetched {
            Ok(Fetched {
                product_id,
                arrived: true,
            }) => {
                self.ready.insert(product_id);
            }
            Ok(Fetched { arrived: false, .. }) => {}
            Err(error) => log::warn!("bluetooth: a picture download stopped: {error}"),
        }
        Some(())
    }

    fn still(&self, product_id: &str) -> PathBuf {
        self.cache.join(product_id).join(STILL)
    }
}

async fn fetched(product_id: String, url: Option<String>, still: PathBuf) -> Fetched {
    let kept = still.clone();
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
    let arrived = already_kept
        || match url.filter(|_| may_fetch) {
            Some(url) => downloaded_into(&url, &still).await,
            None => false,
        };
    Fetched {
        product_id,
        arrived,
    }
}

async fn downloaded_into(url: &str, still: &Path) -> bool {
    let Some(folder) = still.parent() else {
        return false;
    };
    let download = DOWNLOADS.fetch_add(1, Ordering::Relaxed);
    let arriving = still.with_extension(format!(
        "{ARRIVING_SUFFIX}-{}-{download}",
        std::process::id()
    ));
    let arrived = tokio::fs::create_dir_all(folder).await.is_ok()
        && download::downloaded(url, &arriving, MOST_PICTURE_BYTES)
            .await
            .is_ok()
        && tokio::fs::rename(&arriving, still).await.is_ok();
    if !arrived && tokio::fs::remove_file(&arriving).await.is_err() {
        log::debug!(
            "bluetooth: no partial picture to remove at {}",
            arriving.display()
        );
    }
    arrived
}
