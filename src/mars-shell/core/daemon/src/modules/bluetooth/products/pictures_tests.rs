use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;
use tokio::time::Instant;

use super::catalogue::Catalogue;
use super::colours::Art;
use super::pictures::{Pictures, Wanted};
use super::tests::{catalogue, device, objects, scratch};
use crate::modules::bluetooth::dressing::shown;
use crate::modules::bluetooth::products::{NameMatches, Recogniser, Remembered, Twins};
use crate::modules::bluetooth::view;

const COMMIT: &str = "4072bd37e41106a90cbfc3e80ab670bb9e219aab";
const WITH_INTRO: &str = "marshall-emberton-iii";

struct Folders {
    shipped: PathBuf,
    cache: PathBuf,
}

impl Folders {
    fn new(name: &str) -> Folders {
        let shipped = scratch(&format!("{name}-shipped"));
        let cache = scratch(&format!("{name}-cache"));
        let source = json!({"repo": "example/devices", "commit": COMMIT}).to_string();
        fs::write(shipped.join("source.json"), source).expect("written");
        Folders { shipped, cache }
    }

    fn without_a_source(name: &str) -> Folders {
        let folders = Folders::new(name);
        fs::remove_file(folders.shipped.join("source.json")).expect("removed");
        folders
    }

    fn keep(&self, folder: &str, product_id: &str, file: &str) -> PathBuf {
        let kept = self.cache.join(folder).join(product_id).join(file);
        fs::create_dir_all(kept.parent().unwrap_or(Path::new("/"))).expect("made");
        fs::write(&kept, b"picture").expect("written");
        kept
    }

    fn pictures(&self) -> Pictures {
        Pictures::at(&self.shipped, &self.cache)
    }

    fn generic(&self, shape: &str) -> PathBuf {
        self.shipped.join(format!("generic/{shape}.webp"))
    }
}

fn product<'c>(catalogue: &'c Catalogue, folder: &str) -> Art<'c> {
    let (product, colour) = catalogue.by_art_folder(folder).expect("listed");
    catalogue.art(product, colour)
}

#[tokio::test]
async fn a_product_without_its_own_picture_draws_its_category_shape() {
    let folders = Folders::new("generic");
    let catalogue = catalogue();
    let buds = product(&catalogue, "google-pixel-buds-pro-2");
    let mut pictures = folders.pictures();
    pictures.want(buds, Wanted::StillAndIntro, Instant::now());
    assert!(!pictures.arriving(buds));
    assert_eq!(pictures.path_for(buds), folders.generic("earbuds"));
    assert_eq!(pictures.intro_for(buds), None);
}

#[tokio::test]
async fn kept_pictures_are_used_without_fetching() {
    let folders = Folders::new("kept");
    let still = folders.keep(COMMIT, WITH_INTRO, "still.webp");
    let intro = folders.keep(COMMIT, WITH_INTRO, "intro.avif");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::StillAndIntro, Instant::now());
    assert!(pictures.arriving(speaker));
    assert_eq!(pictures.path_for(speaker), folders.generic("speaker"));
    while pictures.arriving(speaker) {
        assert_eq!(pictures.changed().await, Some(()));
    }
    assert_eq!(pictures.path_for(speaker), still);
    assert_eq!(pictures.intro_for(speaker), Some(intro));
}

#[tokio::test]
async fn an_intro_is_got_only_when_wanted() {
    let folders = Folders::new("still-only");
    folders.keep(COMMIT, WITH_INTRO, "still.webp");
    folders.keep(COMMIT, WITH_INTRO, "intro.avif");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::Still, Instant::now());
    pictures.changed().await;
    assert_eq!(pictures.intro_for(speaker), None);
    pictures.want(speaker, Wanted::Still, Instant::now());
    assert!(!pictures.arriving(speaker));
    pictures.want(speaker, Wanted::StillAndIntro, Instant::now());
    assert!(pictures.arriving(speaker));
}

#[tokio::test]
async fn a_failed_picture_is_tried_again_after_a_while() {
    let folders = Folders::without_a_source("retry");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::Still, Instant::now());
    pictures.changed().await;
    assert_eq!(pictures.path_for(speaker), folders.generic("speaker"));
    pictures.want(speaker, Wanted::Still, Instant::now());
    assert!(!pictures.arriving(speaker));
    let still = folders.keep("", WITH_INTRO, "still.webp");
    let later = Instant::now() + Duration::from_secs(31);
    pictures.want(speaker, Wanted::Still, later);
    assert!(pictures.arriving(speaker));
    pictures.changed().await;
    assert_eq!(pictures.path_for(speaker), still);
}

#[tokio::test]
async fn waits_grow_until_the_device_is_seen_again() {
    let folders = Folders::without_a_source("growing");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::Still, Instant::now());
    pictures.changed().await;
    let after_first = Instant::now() + Duration::from_secs(31);
    pictures.want(speaker, Wanted::Still, after_first);
    pictures.changed().await;
    let after_second = Instant::now() + Duration::from_secs(31);
    pictures.want(speaker, Wanted::Still, after_second);
    assert!(!pictures.arriving(speaker));
    pictures.seen_again(speaker);
    pictures.want(speaker, Wanted::Still, after_second);
    assert!(pictures.arriving(speaker));
}

#[tokio::test]
async fn a_still_is_shown_when_its_intro_is_missing() {
    let folders = Folders::without_a_source("no-intro");
    let still = folders.keep("", WITH_INTRO, "still.webp");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::StillAndIntro, Instant::now());
    while pictures.arriving(speaker) {
        pictures.changed().await;
    }
    assert_eq!(pictures.path_for(speaker), still);
    assert_eq!(pictures.intro_for(speaker), None);
    let intro = folders.keep("", WITH_INTRO, "intro.avif");
    let later = Instant::now() + Duration::from_secs(31);
    pictures.want(speaker, Wanted::StillAndIntro, later);
    while pictures.arriving(speaker) {
        pictures.changed().await;
    }
    assert_eq!(pictures.intro_for(speaker), Some(intro));
}

#[tokio::test]
async fn only_a_paired_devices_row_carries_its_intro() {
    let folders = Folders::without_a_source("row-intro");
    folders.keep("", WITH_INTRO, "still.webp");
    let intro = folders.keep("", WITH_INTRO, "intro.avif");
    let catalogue = catalogue();
    let speaker = product(&catalogue, WITH_INTRO);
    let mut pictures = folders.pictures();
    pictures.want(speaker, Wanted::StillAndIntro, Instant::now());
    while pictures.arriving(speaker) {
        pictures.changed().await;
    }
    let row_intro = |paired: bool| {
        let address = "AA:00:00:00:00:31";
        let fields = json!({"Name": "Speaker", "Paired": paired});
        let mut remembered = Remembered::default();
        remembered.remember(address, WITH_INTRO);
        let mut read = view::read(Some(&objects(&[("dev_A", device(address, &fields))])));
        Recogniser {
            catalogue: &catalogue,
            remembered: &remembered,
            names: &mut NameMatches::default(),
            twins: &mut Twins::default(),
        }
        .recognise(&mut read.devices);
        let row = shown(&catalogue, &pictures, &read.devices[0]);
        assert_eq!(row.id.as_deref(), Some(WITH_INTRO));
        row.intro
    };
    assert_eq!(row_intro(true), Some(intro.display().to_string()));
    assert_eq!(row_intro(false), None);
}

#[tokio::test]
async fn a_colours_art_is_kept_apart_from_the_products_usual_one() {
    let folders = Folders::new("colour");
    folders.keep(COMMIT, "marshall-emberton-ii", "still.webp");
    let cream = folders.keep(COMMIT, "marshall-emberton-ii/cream", "still.webp");
    let catalogue = catalogue();
    let in_cream = product(&catalogue, "marshall-emberton-ii/cream");
    let mut pictures = folders.pictures();
    pictures.want(in_cream, Wanted::Still, Instant::now());
    while pictures.arriving(in_cream) {
        pictures.changed().await;
    }
    assert_eq!(pictures.path_for(in_cream), cream);
    let usual = product(&catalogue, "marshall-emberton-ii");
    assert_eq!(pictures.path_for(usual), folders.generic("speaker"));
}
