use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;

use mars_ext::Answer;
use serde_json::{Value, json};

use super::note::Note;

type Check = dyn Fn(&Note) -> Option<bool> + Send + Sync;
type Quieter = Box<Check>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    ShownElsewhere,
    NotShown,
    Maybe,
}

impl Verdict {
    #[must_use]
    pub(super) fn with_hook(self, answer: Answer) -> Verdict {
        match (self, answer) {
            (Verdict::ShownElsewhere, _) | (_, Answer::Cancel) => Verdict::ShownElsewhere,
            (Verdict::Maybe, _) | (_, Answer::Wait) => Verdict::Maybe,
            (Verdict::NotShown, Answer::Pass) => Verdict::NotShown,
        }
    }
}

#[must_use]
pub(super) fn hook_event(note: &Note, again: bool) -> Value {
    json!({
        "id": note.id,
        "again": again,
        "app": note.app,
        "app_id": note.app_id,
        "summary": note.summary,
        "body": note.body_as_sent,
    })
}

struct Registered {
    owner: String,
    quieter: Arc<Check>,
}

#[derive(Clone, Default)]
pub struct Quieters(Arc<Mutex<Vec<Registered>>>);

impl Quieters {
    fn registered(&self) -> MutexGuard<'_, Vec<Registered>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn register(&self, owner: &str, quieter: Quieter) {
        let mut quieters = self.registered();
        quieters.retain(|registered| registered.owner != owner);
        quieters.push(Registered {
            owner: owner.to_string(),
            quieter: Arc::from(quieter),
        });
    }

    #[must_use]
    pub(super) fn verdict(&self, note: &Note) -> Verdict {
        let quieters: Vec<_> = self
            .registered()
            .iter()
            .map(|registered| Arc::clone(&registered.quieter))
            .collect();
        let mut verdict = Verdict::NotShown;
        for quieter in quieters {
            match quieter(note) {
                Some(true) => return Verdict::ShownElsewhere,
                None => verdict = Verdict::Maybe,
                Some(false) => {}
            }
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use mars_ext::Answer;

    use super::Verdict;

    #[test]
    fn a_hooks_cancel_wins_then_any_maybe_and_only_two_passes_show_the_note() {
        for (verdict, answer, decided) in [
            (
                Verdict::ShownElsewhere,
                Answer::Pass,
                Verdict::ShownElsewhere,
            ),
            (Verdict::NotShown, Answer::Cancel, Verdict::ShownElsewhere),
            (Verdict::Maybe, Answer::Cancel, Verdict::ShownElsewhere),
            (Verdict::Maybe, Answer::Pass, Verdict::Maybe),
            (Verdict::NotShown, Answer::Wait, Verdict::Maybe),
            (Verdict::NotShown, Answer::Pass, Verdict::NotShown),
        ] {
            assert_eq!(verdict.with_hook(answer), decided, "{verdict:?} {answer:?}");
        }
    }
}
