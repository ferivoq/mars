use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Duration;

use mars_link_proto::PublicKey;
use serde_json::Value;
use serde_json::json;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::Actor;
use super::Reply;
use super::call::DeviceCall;
use super::call::LONGEST_NUMBER;
use super::call::Own;
use super::call::PLACE_PREFIX;
use super::call::Phase;
use super::errand::Errand;
use super::errand::Whom;
use super::hands_free;
use super::hands_free::Failure;
use super::held::Held;
use super::held::View;
use super::lines::Wanted;
use super::over::Step;
use super::sims::CALLS_OFF;
use super::sims::PHONE_CALLS;
use super::sims::Sims;
use super::words;
use crate::packet::CALL_PLACE;
use crate::packet::Packet;
use crate::phone_numbers::dialed_part;
use crate::presses::Press;

pub(super) const PLACE_LISTING_LIMIT: Duration = Duration::from_secs(8);
pub(super) const PLACE: &str = "place";
const ENDED_SHOWN: Duration = Duration::from_secs(20);
const LATE_LINE_LIMIT: Duration = Duration::from_secs(5);
const JOIN_LIMIT: Duration = Duration::from_secs(45);
const DIALABLE: &str = "0123456789*#,;";
const PLUS: char = '+';
const SEPARATORS: &str = " -.()/";
const CHOOSE_SIM: &str = "choose_sim";
const UNSUPPORTED: &str = "unsupported";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    NoAnswer,
    Unreached,
    ChooseSim,
    PhoneCalls,
    CallsOff,
    CantPlace,
    NotPlaced,
    Unjoined,
}

impl Ending {
    fn of_placed(needs: Option<&str>) -> Self {
        match needs {
            Some(PHONE_CALLS) => Self::PhoneCalls,
            Some(CALLS_OFF) => Self::CallsOff,
            Some(CHOOSE_SIM) => Self::ChooseSim,
            Some(UNSUPPORTED) => Self::CantPlace,
            _ => Self::NotPlaced,
        }
    }

    pub(super) fn words(self, device_name: &str) -> String {
        match self {
            Self::NoAnswer => words::NO_ANSWER_ENDING.to_owned(),
            Self::Unreached => words::unreached(device_name),
            Self::ChooseSim => words::CHOOSE_SIM_ENDING.to_owned(),
            Self::PhoneCalls => words::PHONE_CALLS_NOTE.to_owned(),
            Self::CallsOff => words::CALLS_OFF_ENDING.to_owned(),
            Self::CantPlace => words::CANT_PLACE_ENDING.to_owned(),
            Self::NotPlaced => words::NOT_PLACED_ENDING.to_owned(),
            Self::Unjoined => words::COULDNT_PLACE_ENDING.to_owned(),
        }
    }
}

pub(super) struct Placing {
    pub(super) device: String,
    pub(super) device_name: String,
    pub(super) place_key: String,
    pub(super) key: String,
    pub(super) card: DeviceCall,
    pub(super) reached: bool,
    pub(super) cancelled: bool,
    pub(super) join_by: Instant,
}

impl Placing {
    pub(super) fn follow(&mut self, held: &mut Held, call: &mut DeviceCall) -> Option<String> {
        let joins = call.placed.as_deref() == Some(self.place_key.as_str());
        let moved = (joins && call.key != self.key)
            .then(|| std::mem::replace(&mut self.key, call.key.clone()));
        if let Some(old) = moved.as_deref().filter(|old| old.starts_with(PLACE_PREFIX)) {
            if let Some(before) = held.call(&self.device, old) {
                call.keep_connected(before);
            }
            held.ended(&self.device, old);
        }
        if call.key == self.key {
            call.sim.clone_from(&self.card.sim);
            call.sim_id.clone_from(&self.card.sim_id);
            call.keep_dialed(&self.card);
            self.card.take_caller(call);
            self.reached |= call.phase == Phase::Active;
        }
        moved
    }

    fn is(&self, device: &str, key: &str) -> bool {
        self.device == device && self.key == key
    }

    fn joined(&self) -> bool {
        !self.key.starts_with(PLACE_PREFIX)
    }
}

pub(super) struct Ended {
    device: String,
    device_name: String,
    call: DeviceCall,
    until: Instant,
}

#[derive(Default)]
pub(super) struct Dialer {
    sims: HashMap<String, Sims>,
    pub(super) placing: Option<Placing>,
    ended: Option<Ended>,
    late: Option<JoinHandle<()>>,
    told: u64,
    places: u64,
}

impl Dialer {
    pub(super) fn told_sims(&mut self, device: &str, body: &Value) -> bool {
        self.told += 1;
        let Some(sims) = Sims::read(body, self.told) else {
            return false;
        };
        self.sims.insert(device.to_owned(), sims);
        true
    }

    pub(super) fn sims_by_device(&self) -> &HashMap<String, Sims> {
        &self.sims
    }

    pub(super) fn phone(&self, shown: Option<&str>) -> Option<(&str, &Sims)> {
        shown
            .and_then(|device| self.sims.get_key_value(device))
            .filter(|(_, sims)| sims.can_place())
            .or_else(|| self.latest(Sims::can_place))
            .map(|(device, sims)| (device.as_str(), sims))
    }

    pub(super) fn wanting(&self) -> Option<(&str, &str)> {
        let (device, sims) = self.latest(|sims| sims.needs().is_some())?;
        Some((device.as_str(), sims.needs()?))
    }

    fn latest(&self, fits: impl Fn(&Sims) -> bool) -> Option<(&String, &Sims)> {
        self.sims
            .iter()
            .filter(|(_, sims)| fits(sims))
            .max_by_key(|(_, sims)| sims.order)
    }

    pub(super) fn keep_linked(&mut self, linked: &HashSet<String>) {
        self.sims.retain(|device, _| linked.contains(device));
    }

    pub(super) fn forget(&mut self, device: &str) {
        self.sims.remove(device);
        self.placing.take_if(|placing| placing.device == device);
        self.ended.take_if(|ended| ended.device == device);
    }

    fn next_key(&mut self) -> String {
        self.places += 1;
        format!("{PLACE_PREFIX}{}", self.places)
    }

    fn show_ended(&mut self, placing: &Placing, ending: Ending) {
        self.ended = Some(Ended {
            device: placing.device.clone(),
            device_name: placing.device_name.clone(),
            call: placing.card.ended(ending.words(&placing.device_name)),
            until: Instant::now() + ENDED_SHOWN,
        });
    }

    pub(super) fn due(&self) -> Option<Instant> {
        self.ended.as_ref().map(|ended| ended.until)
    }

    pub(super) fn join_due(&self) -> Option<&Placing> {
        self.placing.as_ref().filter(|placing| !placing.joined())
    }

    fn stop_late(&mut self) {
        if let Some(late) = self.late.take() {
            late.abort();
        }
    }

    pub(super) fn expire(&mut self, now: Instant) {
        self.ended.take_if(|ended| ended.until <= now);
    }

    pub(super) fn close(&mut self) {
        self.ended = None;
    }

    pub(super) fn with_ended(&self, view: View) -> View {
        match &self.ended {
            Some(ended) if view.call.is_none() => View {
                call: Some(ended.call.clone()),
                device: ended.device.clone(),
                account: ended.device_name.clone(),
                own: Own::default(),
            },
            _ => view,
        }
    }

    pub(super) fn cancelling(&mut self, device: &str, key: &str) {
        if let Some(placing) = self
            .placing
            .as_mut()
            .filter(|placing| placing.is(device, key))
        {
            placing.cancelled = true;
        }
    }

    pub(super) fn is_unreached(&self, device: &str, key: &str) -> bool {
        self.placing
            .as_ref()
            .is_some_and(|placing| placing.is(device, key) && !placing.reached)
    }
}

pub(super) fn dialable(number: &str) -> Option<String> {
    let number: String = number
        .trim()
        .chars()
        .filter(|c| !SEPARATORS.contains(*c))
        .collect();
    let rest = number.strip_prefix(PLUS).unwrap_or(&number);
    let fits = number.chars().count() <= LONGEST_NUMBER
        && rest.chars().all(|c| DIALABLE.contains(c))
        && dialed_part(rest).chars().any(|c| c.is_ascii_digit());
    fits.then_some(number)
}

fn needs_words(needs: Option<&str>, device_name: &str) -> String {
    match needs {
        Some(PHONE_CALLS) => words::phone_calls(device_name),
        Some(CALLS_OFF) => words::calls_off(device_name),
        _ => words::NO_PHONE.to_owned(),
    }
}

pub(super) fn sound_note(failure: Failure) -> Option<&'static str> {
    match failure {
        Failure::Unreachable => Some(words::NO_LINK_NOTE),
        Failure::Gone => None,
        Failure::SoundStayed | Failure::OnPhone | Failure::Elsewhere => {
            Some(words::SOUND_STAYED_NOTE)
        }
    }
}

impl Actor {
    pub(super) async fn dial(&mut self, number: &str, sim: &str, reply: Reply) {
        let placed = self.place(number, sim).await;
        reply.send(placed).ok();
    }

    async fn place(&mut self, number: &str, sim: &str) -> Result<(), String> {
        let number = dialable(number).ok_or(words::NOT_A_NUMBER)?;
        if self.here.is_some() || self.underway.is_some() || self.dialer.placing.is_some() {
            return Err(words::UNDER_WAY.to_owned());
        }
        self.dialer.stop_late();
        let shown = self.book.shown();
        let Some((device, sims)) = self
            .dialer
            .phone(shown.as_deref())
            .map(|(device, sims)| (device.to_owned(), sims.clone()))
        else {
            return Err(self.why_no_phone().await);
        };
        let peer: PublicKey = device.parse().map_err(|_| words::NO_PHONE)?;
        let chosen = sims.chosen(sim).ok_or(words::NO_SUCH_SIM)?;
        let device_name = self.name_of(peer).await;
        let key = self.dialer.next_key();
        let name = self.book.name_for(&device, &number).unwrap_or_default();
        let mut card = DeviceCall::placing(key.clone(), &name, &number, super::now_s());
        card.sim_id.clone_from(&chosen.id);
        if sims.listed.len() > 1 {
            card.sim.clone_from(&chosen.label);
        }
        let body = json!({ "key": key, "number": number, "sim": chosen.id });
        let packet = Packet::new(CALL_PLACE, body);
        if !self
            .node
            .send(peer, packet.to_bytes())
            .await
            .unwrap_or(false)
        {
            return Err(words::not_connected(&device_name));
        }
        log::info!("{device}: placing a call");
        self.presses.sent(&device, &key, PLACE);
        self.held.heard(&device, &device_name, card.clone());
        self.dialer.close();
        self.dialer.placing = Some(Placing {
            device: device.clone(),
            device_name: device_name.clone(),
            place_key: key.clone(),
            key,
            card: card.clone(),
            reached: false,
            cancelled: false,
            join_by: Instant::now() + JOIN_LIMIT,
        });
        let whom = Whom {
            device,
            device_name,
            call: card,
        };
        if !self.start(Errand::Place, whom) {
            log::info!("the placed call's sound stays on the phone: it has no Bluetooth route");
        }
        Ok(())
    }

    pub(super) async fn placed(&mut self, peer: PublicKey, body: &Value) {
        let Some(key) = body.get("key").and_then(Value::as_str) else {
            return;
        };
        let device = peer.to_string();
        if !self.presses.answered(&device, key, PLACE) {
            log::debug!("{peer} answered a place nobody is waiting on");
            return;
        }
        let needs = body.get("needs").and_then(Value::as_str);
        let done = body.get("done").and_then(Value::as_bool);
        log::info!("{peer} placed a call: done {done:?}, needs {needs:?}");
        if done == Some(true) {
            return;
        }
        let ending = Ending::of_placed(needs);
        if matches!(ending, Ending::PhoneCalls | Ending::CallsOff) {
            let title = needs_words(needs, &self.name_of(peer).await);
            self.notice(&title, "").await;
        }
        self.place_failed(&device, key, ending);
    }

    async fn why_no_phone(&self) -> String {
        let Some((device, needs)) = self.dialer.wanting() else {
            return words::NO_PHONE.to_owned();
        };
        let Ok(peer) = device.parse::<PublicKey>() else {
            return words::NO_PHONE.to_owned();
        };
        needs_words(Some(needs), &self.name_of(peer).await)
    }

    pub(super) fn join_due(&self) -> Option<Instant> {
        let placing = self.dialer.join_due()?;
        let here = self
            .here
            .as_ref()
            .is_some_and(|here| placing.is(&here.device, &here.key));
        (!here).then_some(placing.join_by)
    }

    pub(super) fn end_unjoined(&mut self, now: Instant) {
        let Some(placing) = self.dialer.join_due() else {
            return;
        };
        if self.join_due().is_some_and(|due| due <= now) {
            let (device, place_key) = (placing.device.clone(), placing.place_key.clone());
            log::info!("{device}: no call joined the placed one in time");
            self.place_failed(&device, &place_key, Ending::Unjoined);
        }
    }

    pub(super) fn place_overdue(&mut self, press: &Press) {
        self.place_failed(&press.device, &press.key, Ending::Unreached);
    }

    fn place_failed(&mut self, device: &str, place_key: &str, ending: Ending) {
        let Some(placing) = self
            .dialer
            .placing
            .take_if(|placing| placing.device == device && placing.place_key == place_key)
        else {
            return;
        };
        if let Some(underway) = self
            .underway
            .take_if(|underway| underway.errand == Errand::Place)
        {
            underway.handle.abort();
            self.let_go(&underway);
        }
        if self
            .here
            .as_ref()
            .is_some_and(|here| placing.is(&here.device, &here.key))
        {
            self.release();
        }
        self.held.ended(device, place_key);
        self.dialer.show_ended(&placing, ending);
    }

    pub(super) fn sims_told(&mut self, peer: PublicKey, body: &Value) {
        if !self.dialer.told_sims(&peer.to_string(), body) {
            log::debug!("{peer} sent SIMs that don't read");
        }
    }

    pub(super) fn follow_place(&mut self, device: &str, call: &mut DeviceCall) {
        let Some(placing) = self
            .dialer
            .placing
            .as_mut()
            .filter(|placing| placing.device == device)
        else {
            return;
        };
        let Some(old) = placing.follow(&mut self.held, call) else {
            return;
        };
        if let Some(here) = self
            .here
            .as_mut()
            .filter(|here| here.device == device && here.key == old)
        {
            here.key.clone_from(&call.key);
            here.call.key.clone_from(&call.key);
        }
        if let Some(underway) = self
            .underway
            .as_mut()
            .filter(|underway| underway.device == device && underway.call.key == old)
        {
            underway.call.key.clone_from(&call.key);
        }
    }

    pub(super) fn here_state(&mut self, generation: u64, step: Step) {
        let Some(here) = self.here.as_mut().filter(|here| here.is(generation)) else {
            return;
        };
        match step {
            Step::Alerting => here.call.alerting = here.call.phase == Phase::Calling,
            Step::Active => {
                here.call.connected(super::now_s());
                if let Some(held) = self.held.call_mut(&here.device, &here.key) {
                    held.connected(here.call.since_s);
                }
                if let Some(placing) = self
                    .dialer
                    .placing
                    .as_mut()
                    .filter(|placing| placing.is(&here.device, &here.key))
                {
                    placing.reached = true;
                }
            }
        }
    }

    pub(super) fn here_over(&mut self, device: &str, key: &str) {
        if key.starts_with(PLACE_PREFIX) {
            self.held.ended(device, key);
        }
    }

    pub(super) fn check_placing(&mut self) {
        let Some(placing) = &self.dialer.placing else {
            return;
        };
        let held = self.held.has_key(&placing.device, &placing.key);
        let here = self
            .here
            .as_ref()
            .is_some_and(|here| placing.is(&here.device, &here.key));
        let taking = self
            .underway
            .as_ref()
            .is_some_and(|underway| underway.errand == Errand::Place);
        if held || here || taking {
            return;
        }
        let Some(placing) = self.dialer.placing.take() else {
            return;
        };
        if !placing.reached && !placing.cancelled {
            self.dialer.show_ended(&placing, Ending::NoAnswer);
        }
    }

    pub(super) async fn cancel_place(&mut self, whom: &Whom) {
        self.dialer.cancelling(&whom.device, &whom.call.key);
        if let Some(underway) = self
            .underway
            .take_if(|underway| underway.errand == Errand::Place)
        {
            underway.handle.abort();
            self.hang_up_late(&underway.address, &underway.call.number);
            self.let_go(&underway);
        }
        let pressed = self
            .send_press(&whom.device, &whom.call.key, whom.call.hang_up_press())
            .await;
        if whom.call.is_placeholder() {
            self.held.ended(&whom.device, &whom.call.key);
        } else {
            self.closes(&whom.device, &whom.call.key);
        }
        if !pressed {
            let title = words::not_connected(&whom.device_name);
            self.notice(&title, "Use the phone for this call.").await;
        }
    }

    fn hang_up_late(&mut self, address: &str, number: &str) {
        let (bus, address, number) = (self.bus.clone(), address.to_owned(), number.to_owned());
        self.dialer.stop_late();
        self.dialer.late = Some(tokio::spawn(async move {
            let Ok(mut listing) = hands_free::watched(&bus).await else {
                return;
            };
            let wanted = Wanted {
                ringing: false,
                number: &number,
                alone: false,
                before: &[],
            };
            let deadline = Instant::now() + LATE_LINE_LIMIT;
            let late = hands_free::shows(&bus, &mut listing, deadline, |parts| {
                wanted.find(parts, &address)
            })
            .await;
            if let Some(found) = late
                && let Err(error) = hands_free::hang_up_call(&bus, &found).await
            {
                log::warn!("a cancelled call's late hands-free line was not hung up: {error}");
            }
        }));
    }
}

#[cfg(test)]
mod tests;
