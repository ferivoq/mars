use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Doing {
    Change,
    Keep,
    TryAgain,
    Restart,
    AddFingerprint,
    OpenStore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CardAction {
    pub(super) doing: Doing,
    pub(super) label: String,
    pub(super) primary: bool,
    pub(super) choice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Card {
    pub(super) text: String,
    pub(super) note: Option<String>,
    pub(super) actions: Vec<CardAction>,
}

impl Doing {
    fn as_str(self) -> &'static str {
        match self {
            Doing::Change => "change",
            Doing::Keep => "keep",
            Doing::TryAgain => "again",
            Doing::Restart => "restart",
            Doing::AddFingerprint => "add_fingerprint",
            Doing::OpenStore => "store",
        }
    }
}

impl CardAction {
    #[must_use]
    pub(super) fn plain(doing: Doing, label: &str) -> CardAction {
        CardAction {
            doing,
            label: label.to_string(),
            primary: false,
            choice: None,
        }
    }

    #[must_use]
    pub(super) fn change(choice: &str, label: &str) -> CardAction {
        CardAction {
            choice: Some(choice.to_string()),
            ..CardAction::plain(Doing::Change, label)
        }
    }

    #[must_use]
    pub(super) fn restart() -> CardAction {
        CardAction::plain(Doing::Restart, "Restart…").primary()
    }

    #[must_use]
    pub(super) fn primary(self) -> CardAction {
        CardAction {
            primary: true,
            ..self
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "do": self.doing.as_str(),
            "label": self.label,
            "primary": self.primary,
            "choice": self.choice,
        })
    }
}

impl Card {
    #[must_use]
    pub(super) fn new(text: impl Into<String>, actions: Vec<CardAction>) -> Card {
        Card {
            text: text.into(),
            note: None,
            actions,
        }
    }

    #[must_use]
    pub(super) fn with_note(self, note: Option<impl Into<String>>) -> Card {
        Card {
            note: note.map(Into::into),
            ..self
        }
    }

    #[must_use]
    pub(super) fn to_json(&self) -> Value {
        json!({
            "text": self.text,
            "note": self.note,
            "actions": self.actions.iter().map(CardAction::to_json).collect::<Vec<Value>>(),
        })
    }
}
