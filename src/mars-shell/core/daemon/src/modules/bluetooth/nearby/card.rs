use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::super::products::{
    self, Catalogue, ColourIndex, Pictures, ProductIndex, Recognised, Source,
};
use super::super::view::{Dev, Read};
use super::monitor::{CLOSE_DBM, FOUND_DUE_WITHIN, Sighting};

const PICTURE_WAIT: Duration = Duration::from_secs(1);
const TWIN_WAIT: Duration = Duration::from_secs(20);
const PAIRING_GIVES_UP: Duration = Duration::from_secs(90);
const CONNECTED_SHOWN: Duration = Duration::from_secs(4);
const FAILED_SHOWN: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Offered,
    Looking { until: Instant },
    Pairing { target: String, until: Instant },
    Connected { until: Instant },
    Failed { words: String, until: Instant },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Then {
    Pair(String),
    StopPairing(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Card {
    pub advert: String,
    pub product: ProductIndex,
    pub colour: Option<ColourIndex>,
    pub step: Step,
    pub reveal: Reveal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reveal {
    Undecided,
    Held { until: Instant },
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FoundReport {
    Awaited { overdue_at: Instant },
    Settled,
}

impl FoundReport {
    fn overdue(self, now: Instant) -> bool {
        matches!(self, FoundReport::Awaited { overdue_at } if overdue_at <= now)
    }
}

#[derive(Default)]
pub(super) struct Cards {
    pub current: Option<Card>,
    declined: HashSet<ProductIndex>,
    close: HashSet<String>,
    shown_close: HashMap<String, FoundReport>,
}

impl Cards {
    pub(super) fn sighted(&mut self, sighting: Sighting) {
        match sighting {
            Sighting::Close(path) => {
                if let Some(report) = self.shown_close.get_mut(&path) {
                    *report = FoundReport::Settled;
                }
                self.close.insert(path);
            }
            Sighting::Gone(path) => {
                self.close.remove(&path);
                self.current
                    .take_if(|card| card.advert == path && card.step == Step::Offered);
            }
        }
    }

    pub(super) fn close_from_the_mirror(&mut self, read: &Read, now: Instant) -> Vec<String> {
        let mut unreported = Vec::new();
        let close_now = read
            .devices
            .iter()
            .filter(|device| close_in_the_mirror(device));
        for device in close_now {
            let Some(report) = self.shown_close.get_mut(&device.path) else {
                self.make_close(&device.path, now);
                continue;
            };
            if report.overdue(now) {
                *report = FoundReport::Settled;
                unreported.push(device.path.clone());
            }
        }
        unreported
    }

    fn make_close(&mut self, advert: &str, now: Instant) {
        let report = if self.close.contains(advert) {
            FoundReport::Settled
        } else {
            FoundReport::Awaited {
                overdue_at: now + FOUND_DUE_WITHIN,
            }
        };
        self.close.insert(advert.to_string());
        self.shown_close.insert(advert.to_string(), report);
    }

    pub(super) fn offer(&mut self, read: &Read) {
        self.forget_vanished(read);
        if self.current.is_some() {
            return;
        }
        let Some((advert, recognised)) = read
            .devices
            .iter()
            .filter(|device| self.close.contains(&device.path) && !device.paired)
            .filter_map(|device| Some((device, known_in_pairing_mode(device)?)))
            .filter(|(_, Recognised { product, .. })| {
                !self.declined.contains(product) && !products::owned(&read.devices, *product)
            })
            .max_by(|(a, _), (b, _)| a.signal().total_cmp(&b.signal()))
        else {
            return;
        };
        self.current = Some(Card {
            advert: advert.path.clone(),
            product: recognised.product,
            colour: recognised.colour,
            step: Step::Offered,
            reveal: Reveal::Undecided,
        });
    }

    pub(super) fn hold_for_picture(&mut self, arriving: bool, now: Instant) {
        let Some(card) = self.current.as_mut() else {
            return;
        };
        card.reveal = match card.reveal {
            Reveal::Undecided if arriving => Reveal::Held {
                until: now + PICTURE_WAIT,
            },
            Reveal::Held { until } if arriving && now < until => Reveal::Held { until },
            Reveal::Undecided | Reveal::Held { .. } | Reveal::Shown => Reveal::Shown,
        };
    }

    fn forget_vanished(&mut self, read: &Read) {
        self.current
            .take_if(|card| card.step == Step::Offered && !in_the_tree(read, &card.advert));
        let vanished = self
            .shown_close
            .extract_if(|advert, _| !in_the_tree(read, advert));
        for (advert, _) in vanished {
            self.close.remove(&advert);
        }
    }

    pub(super) fn bluez_gone(&mut self) {
        self.close.clear();
        self.shown_close.clear();
        self.current.take_if(|card| card.step == Step::Offered);
    }

    pub(super) fn connect(&mut self, read: &Read, now: Instant) -> Option<String> {
        let card = self.current.as_mut()?;
        if card.step != Step::Offered {
            return None;
        }
        card.step = Step::Looking {
            until: now + TWIN_WAIT,
        };
        self.follow(read, now)
    }

    pub(super) fn follow(&mut self, read: &Read, now: Instant) -> Option<String> {
        let card = self.current.as_mut()?;
        match &card.step {
            Step::Looking { .. } => {
                let target = device_to_pair(read, &card.advert)?;
                card.step = pairing(target.clone(), now);
                Some(target)
            }
            Step::Pairing { target, .. } => {
                let connected = read
                    .devices
                    .iter()
                    .any(|device| device.path == *target && device.connected);
                if connected {
                    card.step = Step::Connected {
                        until: now + CONNECTED_SHOWN,
                    };
                }
                None
            }
            Step::Offered | Step::Connected { .. } | Step::Failed { .. } => None,
        }
    }

    pub(super) fn pairing_failed(&mut self, words: String, now: Instant) {
        if let Some(card) = self.current.as_mut() {
            card.step = Step::Failed {
                words,
                until: now + FAILED_SHOWN,
            };
        }
    }

    pub(super) fn dismiss(&mut self) -> Option<String> {
        let card = self.current.take()?;
        match card.step {
            Step::Connected { .. } => None,
            Step::Pairing { target, .. } => {
                self.declined.insert(card.product);
                Some(target)
            }
            Step::Offered | Step::Looking { .. } | Step::Failed { .. } => {
                self.declined.insert(card.product);
                None
            }
        }
    }

    #[must_use]
    pub(super) fn next_expiry(&self) -> Option<Instant> {
        let card = self.current.as_ref()?;
        let revealed_at = match card.reveal {
            Reveal::Held { until } => Some(until),
            Reveal::Undecided | Reveal::Shown => None,
        };
        let step_ends = match &card.step {
            Step::Offered => None,
            Step::Looking { until }
            | Step::Pairing { until, .. }
            | Step::Connected { until }
            | Step::Failed { until, .. } => Some(*until),
        };
        revealed_at.into_iter().chain(step_ends).min()
    }

    pub(super) fn expire(&mut self, now: Instant) -> Option<Then> {
        let card = self.current.as_mut()?;
        match &card.step {
            Step::Looking { until } if *until <= now => {
                let target = card.advert.clone();
                card.step = pairing(target.clone(), now);
                Some(Then::Pair(target))
            }
            Step::Pairing { until, target } if *until <= now => {
                let target = target.clone();
                card.step = Step::Failed {
                    words: "Couldn't connect".into(),
                    until: now + FAILED_SHOWN,
                };
                Some(Then::StopPairing(target))
            }
            Step::Connected { until } | Step::Failed { until, .. } if *until <= now => {
                self.current = None;
                None
            }
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn state(&self, catalogue: &Catalogue, pictures: &Pictures) -> Value {
        let Some(card) = self
            .current
            .as_ref()
            .filter(|card| card.reveal == Reveal::Shown)
        else {
            return json!({"on": false});
        };
        let product = catalogue.product(card.product);
        let art = catalogue.art(card.product, card.colour);
        let (step, device, words) = match &card.step {
            Step::Offered => ("offered", card.advert.as_str(), None),
            Step::Looking { .. } => ("connecting", card.advert.as_str(), None),
            Step::Pairing { target, .. } => ("connecting", target.as_str(), None),
            Step::Connected { .. } => ("connected", card.advert.as_str(), None),
            Step::Failed { words, .. } => ("failed", card.advert.as_str(), Some(words.as_str())),
        };
        json!({
            "on": true, "step": step, "device": device, "error": words,
            "name": product.name, "full_name": product.full_name(), "brand": product.brand,
            "kind": product.category.kind(),
            "picture": pictures.path_for(art).display().to_string(),
            "intro": pictures.intro_for(art).map(|intro| intro.display().to_string()),
        })
    }
}

fn pairing(target: String, now: Instant) -> Step {
    Step::Pairing {
        target,
        until: now + PAIRING_GIVES_UP,
    }
}

fn in_the_tree(read: &Read, path: &str) -> bool {
    read.devices.iter().any(|device| device.path == path)
}

fn close_in_the_mirror(device: &Dev) -> bool {
    !device.paired && device.in_pairing_mode() && device.signal() >= f64::from(CLOSE_DBM)
}

fn known_in_pairing_mode(device: &Dev) -> Option<Recognised> {
    let recognised = device.product?;
    let by_its_advert = matches!(recognised.source, Source::Advert(_));
    (by_its_advert && device.in_pairing_mode()).then_some(recognised)
}

fn device_to_pair(read: &Read, advert: &str) -> Option<String> {
    let advertiser = read.devices.iter().find(|device| device.path == advert)?;
    advertiser
        .pairs_through
        .clone()
        .or_else(|| (!advertiser.seeks_twin()).then(|| advertiser.path.clone()))
}
