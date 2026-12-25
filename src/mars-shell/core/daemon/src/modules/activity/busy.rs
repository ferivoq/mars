use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;
use serde_json::json;

use super::row::Action;
use super::row::Row;
use super::sampler::Usage;

const WORKING_THREADS: f64 = 0.9;
const LONGEST_PAUSE: Duration = Duration::from_secs(3);
const NAMED_AFTER: Duration = Duration::from_secs(20);
const OUTWORKED_AT: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct RowWork<'tick> {
    id: &'tick str,
    can_be_named: bool,
    threads_now: f64,
    share_shown: f64,
}

impl<'tick> RowWork<'tick> {
    #[must_use]
    pub(super) fn of(
        row: &'tick Row,
        usage: &Usage,
        elapsed: Duration,
        game: Option<u32>,
    ) -> RowWork<'tick> {
        let threads_now = if elapsed.is_zero() {
            0.0
        } else {
            usage.cpu_seconds / elapsed.as_secs_f64()
        };
        let being_played = game.is_some_and(|pid| row.pids.contains(&pid));
        RowWork {
            id: &row.id,
            can_be_named: row.actions.contains(&Action::Quit) && !being_played,
            threads_now,
            share_shown: usage.cpu_share,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeptBusy {
    id: String,
    worked: Duration,
}

impl KeptBusy {
    #[must_use]
    pub(super) fn to_json(&self) -> Value {
        json!({"id": self.id, "seconds": self.worked.as_secs()})
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Stretch {
    worked: Duration,
    paused: Duration,
}

impl Stretch {
    fn after(self, working: bool, elapsed: Duration) -> Option<Stretch> {
        if working {
            return Some(Stretch {
                worked: self.worked + elapsed,
                paused: Duration::ZERO,
            });
        }
        let paused = self.paused + elapsed;
        (!self.worked.is_zero() && paused <= LONGEST_PAUSE).then_some(Stretch { paused, ..self })
    }

    fn earns_a_name(self) -> bool {
        self.paused.is_zero() && self.worked >= NAMED_AFTER
    }
}

#[derive(Debug, Default)]
pub(super) struct BusyApps {
    stretches: HashMap<String, Stretch>,
    named: Option<String>,
}

impl BusyApps {
    pub(super) fn record(&mut self, rows: &[RowWork<'_>], elapsed: Duration) -> Option<KeptBusy> {
        self.stretches = rows
            .iter()
            .filter(|row| row.can_be_named)
            .filter_map(|row| {
                let before = self.stretches.get(row.id).copied().unwrap_or_default();
                let stretch = before.after(row.threads_now >= WORKING_THREADS, elapsed)?;
                Some((row.id.to_string(), stretch))
            })
            .collect();
        self.named = self.name_now(rows);
        let id = self.named.clone()?;
        let worked = self.stretches.get(&id)?.worked;
        Some(KeptBusy { id, worked })
    }

    fn name_now(&self, rows: &[RowWork<'_>]) -> Option<String> {
        let busiest = rows
            .iter()
            .max_by(|left, right| left.share_shown.total_cmp(&right.share_shown))?;
        let still_named = rows.iter().find(|row| {
            self.named.as_deref() == Some(row.id)
                && self.stretches.contains_key(row.id)
                && row.share_shown * OUTWORKED_AT > busiest.share_shown
        });
        let newly_named = || {
            self.stretches
                .get(busiest.id)
                .is_some_and(|stretch| stretch.earns_a_name())
                .then_some(busiest)
        };
        still_named
            .or_else(newly_named)
            .map(|row| row.id.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::row::RowKind;
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);
    const THREADS: f64 = 8.0;

    fn app(id: &str, threads: f64) -> RowWork<'_> {
        RowWork {
            id,
            can_be_named: true,
            threads_now: threads,
            share_shown: threads / THREADS,
        }
    }

    fn system(id: &str, threads: f64) -> RowWork<'_> {
        RowWork {
            can_be_named: false,
            ..app(id, threads)
        }
    }

    fn named_after(
        busy: &mut BusyApps,
        seconds: u32,
        rows: &[RowWork<'_>],
    ) -> Option<(String, u64)> {
        (0..seconds)
            .map(|_| busy.record(rows, SECOND))
            .last()
            .flatten()
            .map(|kept| (kept.id, kept.worked.as_secs()))
    }

    fn code_for(seconds: u64) -> (String, u64) {
        ("app/code".to_string(), seconds)
    }

    #[test]
    fn an_app_is_named_after_twenty_seconds_of_work() {
        let mut busy = BusyApps::default();
        assert_eq!(named_after(&mut busy, 19, &[app("app/code", 1.0)]), None);
        assert_eq!(
            named_after(&mut busy, 1, &[app("app/code", 1.0)]),
            Some(code_for(20))
        );
    }

    #[test]
    fn the_app_of_the_open_game_is_never_named() {
        const GAME: u32 = 42;
        let mut row = Row::plain("app/steam".into(), RowKind::App, "Steam".into());
        row.actions = vec![Action::Quit];
        row.pids = vec![7, GAME];
        let usage = Usage::default();
        let can_be_named = |game| RowWork::of(&row, &usage, SECOND, game).can_be_named;
        assert!(can_be_named(None));
        assert!(can_be_named(Some(GAME + 1)));
        assert!(!can_be_named(Some(GAME)));
    }

    #[test]
    fn a_short_pause_keeps_the_name_and_adds_no_time() {
        let mut busy = BusyApps::default();
        named_after(&mut busy, 40, &[app("app/code", 1.0)]);
        assert_eq!(
            named_after(&mut busy, 3, &[app("app/code", 0.6)]),
            Some(code_for(40))
        );
        assert_eq!(
            named_after(&mut busy, 1, &[app("app/code", 1.0)]),
            Some(code_for(41))
        );
    }

    #[test]
    fn a_longer_pause_starts_the_count_over() {
        let mut busy = BusyApps::default();
        named_after(&mut busy, 40, &[app("app/code", 1.0)]);
        assert_eq!(named_after(&mut busy, 4, &[app("app/code", 0.6)]), None);
        assert_eq!(named_after(&mut busy, 19, &[app("app/code", 1.0)]), None);
    }

    #[test]
    fn steady_work_below_a_thread_is_never_named_even_after_a_burst() {
        let mut busy = BusyApps::default();
        assert_eq!(named_after(&mut busy, 90, &[app("app/zen", 0.8)]), None);
        named_after(&mut busy, 1, &[app("app/zen", 4.0)]);
        assert_eq!(named_after(&mut busy, 90, &[app("app/zen", 0.55)]), None);
    }

    #[test]
    fn an_app_is_not_named_while_it_pauses() {
        let mut busy = BusyApps::default();
        let paused = [RowWork {
            threads_now: 0.0,
            ..app("app/code", 6.0)
        }];
        named_after(&mut busy, 19, &[app("app/code", 8.0)]);
        assert_eq!(named_after(&mut busy, 1, &paused), None);
    }

    #[test]
    fn a_row_that_works_harder_hides_the_app_but_not_its_time() {
        let mut busy = BusyApps::default();
        let code = app("app/code", 1.0);
        named_after(&mut busy, 60, &[code]);
        assert_eq!(
            named_after(&mut busy, 1, &[code, system("background", 1.5)]),
            Some(code_for(61))
        );
        assert_eq!(
            named_after(&mut busy, 3, &[code, system("background", 6.0)]),
            None
        );
        assert_eq!(named_after(&mut busy, 1, &[code]), Some(code_for(65)));
    }

    #[test]
    fn the_busiest_app_is_named_once_it_has_worked_long_enough() {
        let mut busy = BusyApps::default();
        let both = [app("app/code", 1.0), app("app/blender", 7.0)];
        named_after(&mut busy, 60, &[app("app/code", 1.0)]);
        assert_eq!(named_after(&mut busy, 19, &both), None);
        assert_eq!(
            named_after(&mut busy, 1, &both),
            Some(("app/blender".to_string(), 20))
        );
    }

    #[test]
    fn two_apps_working_alike_do_not_take_turns() {
        let mut busy = BusyApps::default();
        named_after(&mut busy, 30, &[app("app/code", 1.1), app("app/zen", 1.0)]);
        assert_eq!(
            named_after(&mut busy, 1, &[app("app/code", 1.0), app("app/zen", 1.1)]),
            Some(code_for(31))
        );
    }

    #[test]
    fn an_app_that_closed_is_forgotten() {
        let mut busy = BusyApps::default();
        named_after(&mut busy, 60, &[app("app/code", 2.0)]);
        assert_eq!(named_after(&mut busy, 1, &[]), None);
        assert_eq!(named_after(&mut busy, 1, &[app("app/code", 2.0)]), None);
    }

    #[test]
    fn work_is_counted_in_threads_of_the_last_tick() {
        let row = |actions: &[Action]| Row {
            actions: actions.to_vec(),
            ..Row::plain("app/code".to_string(), RowKind::App, "Code".to_string())
        };
        let usage = Usage {
            cpu_seconds: 3.0,
            cpu_share: 0.1,
            ..Usage::default()
        };
        let quits = row(&[Action::Quit]);
        let work = RowWork::of(&quits, &usage, Duration::from_secs(2), None);
        assert!((work.threads_now - 1.5).abs() < 1e-9 && work.can_be_named);
        let stays = row(&[Action::Restart]);
        let first_look = RowWork::of(&stays, &usage, Duration::ZERO, None);
        assert!(first_look.threads_now.abs() < 1e-9 && !first_look.can_be_named);
    }
}
