use std::hash::DefaultHasher;
use std::hash::Hash;
use std::hash::Hasher;
use std::sync::Arc;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use super::aur_waiting;
use super::aur_waiting::WaitingAurApp;
use crate::aur;
use crate::aur::AurWaiting;
use crate::aur::Newer;
use crate::live;
use crate::live::Live;
use crate::pacman::PackageDbs;
use crate::web_retry::WebRetry;

const LOOKED_UP_AGAIN_AFTER: Duration = Duration::from_mins(30);

pub(crate) enum AurNews {
    Newer(Vec<Newer>),
    Compared(AurWaiting),
    Unreached,
}

pub(crate) struct AurAnswer<'watch> {
    pub(crate) waiting: &'watch AurWaiting,
    pub(crate) reached: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Resting,
    Looking,
    OutOfDate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LastLook {
    Never,
    Reached,
    Unreached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InstalledVersions(u64);

pub(crate) struct AurWatch {
    asks: Sender<Arc<Live>>,
    look: Look,
    last_look: LastLook,
    looked_at: InstalledVersions,
    waiting: AurWaiting,
    apps: Vec<WaitingAurApp>,
    due: Option<Instant>,
    retry: WebRetry,
}

impl AurWatch {
    #[must_use]
    pub(crate) fn started(news: impl Fn(AurNews) + Send + 'static) -> AurWatch {
        let (asks, asked) = mpsc::channel();
        thread::Builder::new()
            .name("aur-updates".to_string())
            .spawn(move || look_until_dropped(&asked, &news))
            .expect("the process can start one thread for AUR updates");
        AurWatch::asking(asks)
    }

    fn asking(asks: Sender<Arc<Live>>) -> AurWatch {
        AurWatch {
            asks,
            look: Look::Resting,
            last_look: LastLook::Never,
            looked_at: InstalledVersions::of(&PackageDbs::default()),
            waiting: AurWaiting::default(),
            apps: Vec::new(),
            due: None,
            retry: WebRetry::default(),
        }
    }

    #[must_use]
    pub(crate) fn apps(&self) -> &[WaitingAurApp] {
        &self.apps
    }

    #[must_use]
    pub(crate) fn answer(&self) -> Option<AurAnswer<'_>> {
        if self.look != Look::Resting || self.last_look == LastLook::Never {
            return None;
        }
        Some(AurAnswer {
            waiting: &self.waiting,
            reached: self.last_look == LastLook::Reached,
        })
    }

    pub(crate) fn look(&mut self, live: &Arc<Live>) {
        if self.look != Look::Resting {
            self.look = Look::OutOfDate;
            return;
        }
        self.look = Look::Looking;
        self.looked_at = InstalledVersions::of(&live.packages);
        self.due = None;
        self.asks
            .send(Arc::clone(live))
            .expect("the AUR updates thread runs until its AurWatch drops");
    }

    pub(crate) fn look_unless_current(&mut self, live: &Arc<Live>, now: Instant) {
        let same_packages = self.looked_at == InstalledVersions::of(&live.packages);
        let is_current = match self.look {
            Look::Looking => same_packages,
            Look::OutOfDate => true,
            Look::Resting => {
                same_packages
                    && self.last_look == LastLook::Reached
                    && self.due.is_some_and(|due| now < due)
            }
        };
        if !is_current {
            self.look(live);
        }
    }

    pub(crate) fn heard(&mut self, news: AurNews, live: &Arc<Live>) {
        match news {
            AurNews::Newer(newer) => {
                self.apps = aur_waiting::not_compared_yet(newer, &self.apps);
            }
            AurNews::Compared(waiting) => {
                self.apps = aur_waiting::compared(&waiting, &self.apps);
                self.waiting = waiting;
                self.last_look = LastLook::Reached;
                self.retry.forget();
                self.ended(Some(Instant::now() + LOOKED_UP_AGAIN_AFTER), live);
            }
            AurNews::Unreached => {
                self.last_look = LastLook::Unreached;
                self.retry.unreached(Instant::now());
                self.ended(None, live);
            }
        }
    }

    #[must_use]
    pub(crate) fn due_in(&self, now: Instant) -> Option<Duration> {
        if self.look != Look::Resting {
            return None;
        }
        let again = self.due.map(|due| due.saturating_duration_since(now));
        [again, self.retry.due_in(now)].into_iter().flatten().min()
    }

    #[must_use]
    pub(crate) fn take_due(&mut self, now: Instant) -> bool {
        if self.look != Look::Resting {
            return false;
        }
        let again = self.due.take_if(|due| *due <= now).is_some();
        self.retry.take_due(now) || again
    }

    fn ended(&mut self, due: Option<Instant>, live: &Arc<Live>) {
        let out_of_date = self.look == Look::OutOfDate;
        self.look = Look::Resting;
        self.due = due;
        if out_of_date {
            self.look(live);
        }
    }
}

impl InstalledVersions {
    fn of(packages: &PackageDbs) -> InstalledVersions {
        let mut hasher = DefaultHasher::new();
        for package in packages.all_installed() {
            (package.name, package.version).hash(&mut hasher);
        }
        InstalledVersions(hasher.finish())
    }
}

fn look_until_dropped(asked: &Receiver<Arc<Live>>, news: &impl Fn(AurNews)) {
    while let Ok(live) = asked.recv() {
        let packages = &live.packages;
        let newer = match aur::newer(packages) {
            Ok(newer) => newer,
            Err(error) => {
                log::info!("looking for AUR updates: {error}");
                news(AurNews::Unreached);
                continue;
            }
        };
        if newer.is_empty() {
            news(AurNews::Compared(AurWaiting::default()));
            continue;
        }
        news(AurNews::Newer(newer.listed()));
        let waiting = aur::compared(&newer, packages, &live::pacman_db_folder());
        news(AurNews::Compared(waiting));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch() -> (AurWatch, Receiver<Arc<Live>>) {
        let (asks, asked) = mpsc::channel();
        (AurWatch::asking(asks), asked)
    }

    #[test]
    fn a_look_asked_for_during_another_follows_it_once() {
        let (mut watch, asked) = watch();
        let live = Arc::new(Live::default());
        for _ in 0..3 {
            watch.look(&live);
        }
        assert_eq!(asked.try_iter().count(), 1);
        watch.heard(AurNews::Compared(AurWaiting::default()), &live);
        assert_eq!(asked.try_iter().count(), 1);
        watch.heard(AurNews::Compared(AurWaiting::default()), &live);
        assert_eq!(asked.try_iter().count(), 0);
    }

    #[test]
    fn nothing_is_due_while_looking_and_an_unreached_aur_is_due_sooner() {
        let (mut watch, _asked) = watch();
        let live = Arc::new(Live::default());
        assert_eq!(watch.due_in(Instant::now()), None);
        watch.look(&live);
        assert_eq!(watch.due_in(Instant::now()), None);
        watch.heard(AurNews::Unreached, &live);
        let retried = watch.due_in(Instant::now()).unwrap();
        watch.look(&live);
        assert_eq!(watch.due_in(Instant::now()), None);
        watch.heard(AurNews::Compared(AurWaiting::default()), &live);
        let again = watch.due_in(Instant::now()).unwrap();
        assert!(retried < again);
        assert!(!watch.take_due(Instant::now()));
        assert!(watch.take_due(Instant::now() + LOOKED_UP_AGAIN_AFTER));
        assert_eq!(watch.due_in(Instant::now()), None);
    }

    #[test]
    fn apps_stay_listed_while_the_aur_cant_be_reached() {
        let (mut watch, _asked) = watch();
        let live = Arc::new(Live::default());
        watch.heard(
            AurNews::Newer(vec![Newer {
                package: "tool".to_string(),
                base: "tool".to_string(),
                to: "2.0-1".to_string(),
            }]),
            &live,
        );
        watch.heard(AurNews::Unreached, &live);
        assert_eq!(watch.apps().len(), 1);
    }

    fn live_with(version: &str) -> Arc<Live> {
        let desc = format!("%NAME%\ntool\n\n%VERSION%\n{version}\n\n");
        Arc::new(Live {
            packages: PackageDbs::of_descs(&[("tool", desc.as_str())], &[]),
            ..Live::default()
        })
    }

    #[test]
    fn a_plan_uses_the_last_look_until_it_is_old_or_a_package_changed() {
        let (mut watch, asked) = watch();
        let now = Instant::now();
        let (old, new) = (live_with("1.0-1"), live_with("2.0-1"));
        watch.look_unless_current(&old, now);
        watch.look_unless_current(&old, now);
        assert_eq!(asked.try_iter().count(), 1);
        assert!(watch.answer().is_none());
        watch.heard(AurNews::Compared(AurWaiting::default()), &old);
        assert!(watch.answer().unwrap().reached);

        watch.look_unless_current(&live_with("1.0-1"), now);
        assert_eq!(asked.try_iter().count(), 0);
        watch.look_unless_current(&new, now);
        assert_eq!(asked.try_iter().count(), 1);
        watch.heard(AurNews::Compared(AurWaiting::default()), &new);
        watch.look_unless_current(&new, Instant::now() + LOOKED_UP_AGAIN_AFTER);
        assert_eq!(asked.try_iter().count(), 1);
    }

    #[test]
    fn an_unreached_aur_is_an_answer_that_is_asked_for_again() {
        let (mut watch, asked) = watch();
        let live = Arc::new(Live::default());
        assert!(watch.answer().is_none());
        watch.look(&live);
        watch.heard(AurNews::Unreached, &live);
        assert!(!watch.answer().unwrap().reached);
        watch.look_unless_current(&live, Instant::now());
        assert!(watch.answer().is_none());
        assert_eq!(asked.try_iter().count(), 2);
    }
}
