use serde_json::{Value, json};

use super::ipp::Group;

const LOW_PERCENT: i64 = 10;
const PROCESSING: i64 = 4;
const STOPPED: i64 = 5;
const NOTED_ONLY: [&str; 2] = ["-warning", "-report"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum State {
    #[default]
    Unread,
    Ready,
    LowSupply,
    Printing,
    Paused,
    OutOfSupply,
    OutOfPaper,
    CoverOpen,
    PaperJam,
    NotAnswering,
}

impl State {
    pub(super) fn words(self, supply: &str) -> String {
        match self {
            State::Unread => String::new(),
            State::Ready => "Ready".to_string(),
            State::LowSupply => format!("Low on {supply}"),
            State::Printing => "Printing".to_string(),
            State::Paused => "Paused".to_string(),
            State::OutOfSupply => format!("Out of {supply}"),
            State::OutOfPaper => "Out of paper".to_string(),
            State::CoverOpen => "Cover open".to_string(),
            State::PaperJam => "Paper jam".to_string(),
            State::NotAnswering => "Not answering".to_string(),
        }
    }

    pub(super) fn stops_printing(self) -> bool {
        self > State::Printing
    }

    fn of_reason(reason: &str) -> Option<State> {
        match reason {
            "media-empty" | "media-needed" => Some(State::OutOfPaper),
            "media-jam" => Some(State::PaperJam),
            "cover-open" | "door-open" => Some(State::CoverOpen),
            "toner-empty" | "marker-supply-empty" => Some(State::OutOfSupply),
            "toner-low" | "marker-supply-low" => Some(State::LowSupply),
            "paused" => Some(State::Paused),
            "offline" | "connecting-to-device" => Some(State::NotAnswering),
            _ => None,
        }
    }

    pub(super) fn of(attributes: &Group) -> State {
        let activity = attributes.number("printer-state");
        let prints_on = activity == Some(PROCESSING);
        let doing = match activity {
            Some(PROCESSING) => State::Printing,
            Some(STOPPED) => State::Paused,
            _ => State::Ready,
        };
        let reported = attributes.texts("printer-state-reasons");
        reported
            .into_iter()
            .filter_map(|reason| {
                let noted = NOTED_ONLY
                    .iter()
                    .find_map(|severity| reason.strip_suffix(severity));
                match noted {
                    Some(_) if prints_on => None,
                    Some(noted) => State::of_reason(noted),
                    None => State::of_reason(reason.strip_suffix("-error").unwrap_or(reason)),
                }
            })
            .fold(doing, State::max)
    }

    pub(super) fn of_queue(attributes: &Group) -> State {
        match attributes.number("printer-state") {
            Some(STOPPED) => State::Paused,
            _ => State::Unread,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Look {
    Laser,
    Inkjet,
    #[default]
    Plain,
}

impl Look {
    pub(super) fn name(self) -> &'static str {
        match self {
            Look::Laser => "laser",
            Look::Inkjet => "inkjet",
            Look::Plain => "printer",
        }
    }

    pub(super) fn supply(self) -> &'static str {
        match self {
            Look::Laser => "toner",
            Look::Inkjet | Look::Plain => "ink",
        }
    }

    pub(super) fn of(attributes: &Group) -> Look {
        let kinds = attributes.texts("marker-types");
        if kinds.iter().any(|kind| kind.starts_with("toner")) {
            Look::Laser
        } else if kinds.iter().any(|kind| kind.starts_with("ink")) {
            Look::Inkjet
        } else {
            Look::Plain
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Supply {
    name: String,
    colour: String,
    percent: i64,
}

impl Supply {
    pub(super) fn told(&self) -> Value {
        json!({
            "name": self.name,
            "colour": self.colour,
            "percent": self.percent,
            "low": self.percent <= LOW_PERCENT,
        })
    }

    pub(super) fn all(attributes: &Group) -> Vec<Supply> {
        let names = attributes.texts("marker-names");
        let colours = attributes.texts("marker-colors");
        let kinds = attributes.texts("marker-types");
        attributes
            .values("marker-levels")
            .enumerate()
            .filter(|(at, _)| !kinds.get(*at).is_some_and(|kind| kind.starts_with("waste")))
            .filter_map(|(at, level)| {
                let percent = level.as_i64().filter(|level| (0..=100).contains(level))?;
                Some(Supply {
                    name: names.get(at).copied().unwrap_or_default().to_string(),
                    colour: colours.get(at).copied().unwrap_or_default().to_string(),
                    percent,
                })
            })
            .collect()
    }
}
