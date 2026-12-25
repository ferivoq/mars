use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::ddc;
use super::ddc::DdcError;
use super::news::Answered;
use super::news::News;
use crate::hub::Hub;
use crate::util;

const ARRANGEMENT: &str = "arrangement";
const WAITS_BEFORE_EACH_LOOK: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];
const SLEPT_AT_LEAST: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Looks {
    next_at: Option<Instant>,
    taken: usize,
}

impl Looks {
    fn waiting(taken: usize) -> Looks {
        Looks {
            next_at: WAITS_BEFORE_EACH_LOOK
                .get(taken)
                .map(|wait| Instant::now() + *wait),
            taken,
        }
    }

    fn at_once() -> Looks {
        Looks {
            next_at: Some(Instant::now()),
            taken: 0,
        }
    }

    fn after_one_missed(&self) -> Looks {
        Looks::waiting(self.taken + 1)
    }
}

struct Finder {
    hub: Hub,
    news: mpsc::UnboundedSender<News>,
    lit: BTreeSet<String>,
    looks: Looks,
    asleep_at_last_look: Duration,
}

pub(super) async fn find(
    hub: Hub,
    news: mpsc::UnboundedSender<News>,
    mut asked: mpsc::UnboundedReceiver<()>,
) {
    let mut arrangement = hub.follow(&[ARRANGEMENT]);
    let mut finder = Finder {
        hub,
        news,
        lit: BTreeSet::new(),
        looks: Looks::default(),
        asleep_at_last_look: util::time_asleep(),
    };
    finder.arrangement_changed();
    loop {
        tokio::select! {
            _ = arrangement.changed_topics() => finder.arrangement_changed(),
            wanted = asked.recv() => {
                if wanted.is_none() {
                    return;
                }
                finder.asked_to_look();
            }
            () = util::sleep_until(finder.looks.next_at) => finder.look().await,
        }
    }
}

impl Finder {
    fn arrangement_changed(&mut self) {
        let lit = lit_outside_screens(self.hub.get(ARRANGEMENT).as_ref());
        if lit != self.lit {
            self.lit = lit;
            util::send_if_listening(&self.news, News::Lit(self.lit.clone()));
            self.looks = if self.lit.is_empty() {
                Looks::default()
            } else {
                Looks::waiting(0)
            };
            return;
        }
        let slept = util::time_asleep() > self.asleep_at_last_look + SLEPT_AT_LEAST;
        if slept && !self.lit.is_empty() && self.looks.next_at.is_none() {
            self.looks = Looks::waiting(0);
        }
    }

    fn asked_to_look(&mut self) {
        if !self.lit.is_empty() {
            self.looks = Looks::at_once();
        }
    }

    async fn look(&mut self) {
        self.asleep_at_last_look = util::time_asleep();
        let answered = match answering(&self.lit).await {
            Ok(answered) => answered,
            Err(DdcError::Missing) => {
                self.looks = Looks::default();
                return;
            }
            Err(error) => {
                self.looks = self.looks.after_one_missed();
                if self.looks.next_at.is_none() {
                    log::warn!("display: looking for outside screens over DDC: {error}");
                }
                return;
            }
        };
        let silent: Vec<&str> = self
            .lit
            .iter()
            .filter(|connector| {
                !answered
                    .iter()
                    .any(|one| &one.found.connector == *connector)
            })
            .map(String::as_str)
            .collect();
        self.looks = if silent.is_empty() {
            Looks::default()
        } else {
            self.looks.after_one_missed()
        };
        if !silent.is_empty() && self.looks.next_at.is_none() {
            log::info!("display: {} gave no brightness over DDC", silent.join(", "));
        }
        util::send_if_listening(&self.news, News::Answered(answered));
    }
}

async fn answering(lit: &BTreeSet<String>) -> Result<Vec<Answered>, DdcError> {
    let mut answered = Vec::new();
    for found in ddc::detect().await? {
        if !lit.contains(&found.connector) {
            continue;
        }
        if let Ok(reading) = ddc::read_brightness(found.bus).await {
            answered.push(Answered { found, reading });
        }
    }
    Ok(answered)
}

fn lit_outside_screens(arrangement: Option<&Value>) -> BTreeSet<String> {
    let things = arrangement.and_then(|shown| shown["things"].as_array());
    things
        .into_iter()
        .flatten()
        .filter(|thing| thing["internal"] == false && thing["use"] != "off")
        .filter_map(|thing| thing["connector"].as_str().map(str::to_owned))
        .collect()
}
