use std::future::Future;

use mars_link_proto::PublicKey;
use serde_json::json;

use super::Actor;
use super::Event;
use super::Reply;
use super::Wish;
use super::call::ANSWER;
use super::call::DeviceCall;
use super::errand::Errand;
use super::errand::Whom;
use super::hands_free;
use super::hands_free::Failure;
use super::hands_free::Here;
use super::hands_free::Hold;
use super::hands_free::Taken;
use super::over;
use super::over::End;
use super::place::sound_note;
use super::transport;
use super::uplink;
use super::words;
use crate::packet::CALL_PRESS;
use crate::packet::Packet;

const ONLY_ON_PHONE: &str = "Answer on your phone";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HangUp {
    Here,
    Taking,
    Nothing,
    Press,
    PressThenHandsFree,
    Cancel,
}

#[derive(Clone, Copy, Default)]
struct Standing {
    shown: Option<Shown>,
    errand: Option<(Errand, bool)>,
}

#[derive(Clone, Copy, Default)]
struct Shown {
    here: bool,
    closing: bool,
    placed: bool,
}

impl Standing {
    fn hang_up(self) -> HangUp {
        let Some(shown) = self.shown else {
            return if matches!(self.errand, Some((Errand::Answer, _))) {
                HangUp::Taking
            } else {
                HangUp::Here
            };
        };
        if shown.here {
            return HangUp::Here;
        }
        match self.errand {
            Some((Errand::Answer, true)) => HangUp::Taking,
            Some((Errand::End, true)) => HangUp::Nothing,
            Some((Errand::Place, true)) if shown.placed => HangUp::Cancel,
            Some((Errand::Bring | Errand::Place, true) | (_, false)) => HangUp::Press,
            None if shown.closing => HangUp::Nothing,
            None if shown.placed => HangUp::Cancel,
            None => HangUp::PressThenHandsFree,
        }
    }
}

pub(super) struct Leaving {
    pub(super) hold: Hold,
    pub(super) waits: Option<Reply>,
}

impl Actor {
    pub(super) async fn wished(&mut self, wish: Wish) {
        match wish {
            Wish::Answer(reply) => self.answer(reply).await,
            Wish::HangUp => self.hang_up().await,
            Wish::Mute(on) => self.mute(on),
            Wish::Dial { number, sim, reply } => self.dial(&number, &sim, reply).await,
            Wish::Close => self.dialer.close(),
            Wish::Tones { tones, reply } => self.send_tones(tones, reply),
            Wish::ToPhone(reply) => self.sound_to_phone(reply),
            Wish::Bring(reply) => self.bring(reply),
        }
    }

    async fn answer(&mut self, reply: Reply) {
        let own = self.view().own;
        if self.answering() {
            reply.send(Err(words::TAKING.to_owned())).ok();
            return;
        }
        let Some((device, call, device_name)) = self.held.shown().filter(|_| own.offers.answer)
        else {
            reply.send(Err(ONLY_ON_PHONE.to_owned())).ok();
            return;
        };
        let whom = Whom {
            device: device.to_owned(),
            device_name: device_name.to_owned(),
            call: call.clone(),
        };
        let started = self.start(Errand::Answer, whom.clone());
        reply
            .send(
                started
                    .then_some(())
                    .ok_or_else(|| ONLY_ON_PHONE.to_owned()),
            )
            .ok();
        if started {
            self.send_press(&whom.device, &whom.call.key, ANSWER).await;
        }
    }

    pub(super) async fn taken(&mut self, id: u64, result: Result<Taken, Failure>) {
        let Some(underway) = self.underway.take_if(|underway| underway.id == id) else {
            log::debug!("a finished answer nobody waits for any more was dropped");
            return;
        };
        match result {
            Ok(taken) => {
                let watcher = over::watch(
                    self.bus.clone(),
                    taken.found.clone(),
                    id,
                    self.events.clone(),
                );
                let told = self
                    .held
                    .call(&underway.device, &underway.call.key)
                    .unwrap_or(&underway.call);
                let call = if matches!(underway.errand, Errand::Place | Errand::Bring) {
                    told.clone()
                } else {
                    told.answered(super::now_s())
                };
                self.here = Some(Here {
                    device: underway.device,
                    device_name: underway.device_name,
                    key: underway.call.key.clone(),
                    call,
                    address: underway.address,
                    found: taken.found,
                    muted: false,
                    hold: taken.hold,
                    generation: id,
                    watcher: Some(watcher),
                });
            }
            Err(failure) => {
                self.let_go(&underway);
                let note = if matches!(underway.errand, Errand::Place | Errand::Bring) {
                    sound_note(failure)
                } else {
                    Some(failure.note())
                };
                if let Some(note) = note {
                    self.held.noted(&underway.device, &underway.call.key, note);
                    self.notice(note, "").await;
                }
            }
        }
    }

    pub(super) async fn here_ended(&mut self, generation: u64, end: End) {
        let Some(here) = self.here.as_ref().filter(|here| here.is(generation)) else {
            return;
        };
        let (device, key) = (here.device.clone(), here.key.clone());
        match end {
            End::Over => {
                self.here_over(&device, &key);
                self.closes(&device, &key);
            }
            End::Lost => {}
            End::SoundMoved => {
                self.held.noted(&device, &key, words::SOUND_MOVED_NOTE);
                self.notice(words::SOUND_MOVED_NOTE, "").await;
            }
        }
        self.release();
    }

    async fn hang_up(&mut self) {
        let shown = self
            .held
            .shown()
            .map(|(device, call, name)| (device.to_owned(), call.clone(), name.to_owned()));
        let at = |device: &'_ str, key: &'_ str| {
            shown
                .as_ref()
                .is_some_and(|(shown, call, _)| shown == device && call.key == key)
        };
        let standing = Standing {
            shown: shown.as_ref().map(|(device, call, _)| Shown {
                here: self
                    .here
                    .as_ref()
                    .is_some_and(|here| at(&here.device, &here.key)),
                closing: self
                    .closing
                    .as_ref()
                    .is_some_and(|closing| at(&closing.device, &closing.key)),
                placed: self.dialer.is_unreached(device, &call.key),
            }),
            errand: self.underway.as_ref().map(|underway| {
                let same = at(&underway.device, &underway.call.key);
                (underway.errand, same)
            }),
        };
        let way = standing.hang_up();
        let whom = shown.map(|(device, call, device_name)| Whom {
            device,
            device_name,
            call,
        });
        if let Some(whom) = &whom {
            self.dialer.cancelling(&whom.device, &whom.call.key);
        }
        match (way, whom) {
            (HangUp::Here, _) => self.hang_up_here_or_say_none().await,
            (HangUp::Taking, _) => self.notice(words::TAKING, "").await,
            (HangUp::Nothing, _) | (_, None) => {}
            (HangUp::Cancel, Some(whom)) => self.cancel_place(&whom).await,
            (HangUp::Press | HangUp::PressThenHandsFree, Some(whom)) => {
                self.press(&whom.device, &whom.call, &whom.device_name)
                    .await;
            }
        }
    }

    fn answering(&self) -> bool {
        self.underway
            .as_ref()
            .is_some_and(|underway| underway.errand == Errand::Answer)
    }

    pub(super) async fn press(&mut self, device: &str, call: &DeviceCall, name: &str) {
        if self
            .send_press(device, &call.key, call.hang_up_press())
            .await
        {
            return;
        }
        if self.ends_over_bluetooth(device, call, name) {
            return;
        }
        let title = format!("{name} isn't connected");
        self.notice(&title, "Use the phone for this call.").await;
    }

    pub(super) async fn send_press(&mut self, device: &str, key: &str, what: &str) -> bool {
        let Ok(peer) = device.parse::<PublicKey>() else {
            return false;
        };
        log::info!("{device}: pressing {what} on the phone's call");
        let packet = Packet::new(CALL_PRESS, json!({ "key": key, "what": what }));
        let sent = self
            .node
            .send(peer, packet.to_bytes())
            .await
            .unwrap_or(false);
        if sent {
            self.presses.sent(device, key, what);
        }
        sent
    }

    async fn hang_up_here_or_say_none(&self) {
        let Some(here) = &self.here else {
            self.notice(words::NO_CALL, "").await;
            return;
        };
        if let Err(error) = hands_free::hang_up_call(&self.bus, &here.found).await {
            log::warn!("the hands-free call was not hung up: {error}");
            self.notice(&words::not_hung_up(&here.device_name), "")
                .await;
        }
    }

    fn mute(&self, on: bool) {
        let Some(here) = &self.here else {
            return;
        };
        let (address, generation, events) =
            (here.address.clone(), here.generation, self.events.clone());
        tokio::spawn(async move {
            let result = uplink::set_muted(&address, on)
                .await
                .map_err(|error| error.to_string());
            events
                .send(Event::Muted {
                    generation,
                    on,
                    result,
                })
                .ok();
        });
    }

    pub(super) async fn muted(&mut self, generation: u64, on: bool, result: Result<(), String>) {
        let Some(here) = self.here.as_mut().filter(|here| here.is(generation)) else {
            return;
        };
        match result {
            Ok(()) => here.muted = on,
            Err(error) => {
                log::warn!(
                    "the laptop's mic was not {}: {error}",
                    if on { "muted" } else { "unmuted" }
                );
                self.notice(words::NOT_MUTED, "").await;
            }
        }
    }

    pub(super) fn release(&mut self) {
        let Some(here) = self.here.take() else {
            return;
        };
        let (device, address, hold) = (here.device.clone(), here.address.clone(), here.hold);
        drop(here);
        self.drop_later(&device, &address, hold);
    }

    pub(super) fn drop_later(&mut self, device: &str, address: &str, hold: Hold) {
        if self.bluetooth.is_some() {
            self.drop_after(
                device,
                address,
                async move { Leaving { hold, waits: None } },
            );
        }
    }

    pub(super) fn drop_after(
        &mut self,
        device: &str,
        address: &str,
        first: impl Future<Output = Leaving> + Send + 'static,
    ) {
        let route = self.bluetooth.clone();
        let previous = self.releasing.take();
        let (device, address) = (device.to_owned(), address.to_owned());
        self.releasing = Some(tokio::spawn(async move {
            let Leaving { hold, waits } = first.await;
            if let Some(previous) = previous {
                previous.await.ok();
            }
            let let_go = match route {
                Some(route) => hands_free::drop_link(&route, &device, &address, hold).await,
                None => false,
            };
            if let Some(waits) = waits {
                let moved = let_go
                    .then_some(())
                    .ok_or_else(|| words::NOT_TO_PHONE.to_owned());
                waits.send(moved).ok();
            }
        }));
    }

    pub(super) async fn stop(&mut self) {
        if let Some(underway) = self.underway.take() {
            underway.handle.abort();
            self.let_go(&underway);
        }
        if let Some(here) = self.here.take() {
            if let Err(error) = transport::set_reject(&self.bus, &here.found.gateway, true).await {
                log::warn!("{error}");
            }
            if let Some(route) = &self.bluetooth {
                let previous = self.releasing.take();
                if let Some(previous) = previous {
                    previous.await.ok();
                }
                let whoever_made_it = Hold::Made;
                hands_free::drop_link(route, &here.device, &here.address, whoever_made_it).await;
            }
        }
        if let Some(releasing) = self.releasing.take() {
            releasing.await.ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown() -> Standing {
        at(Shown::default())
    }

    fn at(shown: Shown) -> Standing {
        Standing {
            shown: Some(shown),
            ..Standing::default()
        }
    }

    #[test]
    fn with_no_call_shown_a_hang_up_is_for_the_call_here_unless_one_is_being_answered() {
        assert_eq!(Standing::default().hang_up(), HangUp::Here);
        let answering = Standing {
            errand: Some((Errand::Answer, false)),
            ..Standing::default()
        };
        assert_eq!(answering.hang_up(), HangUp::Taking);
        let ending = Standing {
            errand: Some((Errand::End, false)),
            ..Standing::default()
        };
        assert_eq!(ending.hang_up(), HangUp::Here);
    }

    #[test]
    fn the_call_here_is_hung_up_here_whatever_else_goes_on() {
        let here = Standing {
            errand: Some((Errand::End, false)),
            ..at(Shown {
                here: true,
                ..Shown::default()
            })
        };
        assert_eq!(here.hang_up(), HangUp::Here);
    }

    #[test]
    fn a_call_on_the_phone_goes_over_hands_free_when_nothing_else_is_under_way() {
        assert_eq!(shown().hang_up(), HangUp::PressThenHandsFree);
    }

    #[test]
    fn during_an_errand_another_call_is_pressed_and_the_errands_own_is_left() {
        for errand in [Errand::Answer, Errand::End] {
            let another = Standing {
                errand: Some((errand, false)),
                ..shown()
            };
            assert_eq!(another.hang_up(), HangUp::Press);
        }
        let answered = Standing {
            errand: Some((Errand::Answer, true)),
            ..shown()
        };
        assert_eq!(answered.hang_up(), HangUp::Taking);
        let ended = Standing {
            errand: Some((Errand::End, true)),
            ..shown()
        };
        assert_eq!(ended.hang_up(), HangUp::Nothing);
    }

    #[test]
    fn a_placed_call_is_cancelled_at_every_step_before_it_is_here() {
        let placed = Shown {
            placed: true,
            ..Shown::default()
        };
        let taking = Standing {
            errand: Some((Errand::Place, true)),
            ..at(placed)
        };
        assert_eq!(taking.hang_up(), HangUp::Cancel);
        assert_eq!(at(placed).hang_up(), HangUp::Cancel);
        let here = at(Shown {
            here: true,
            ..placed
        });
        assert_eq!(here.hang_up(), HangUp::Here);
        let closing = at(Shown {
            closing: true,
            ..placed
        });
        assert_eq!(closing.hang_up(), HangUp::Nothing);
        let another = Standing {
            errand: Some((Errand::Place, false)),
            ..shown()
        };
        assert_eq!(another.hang_up(), HangUp::Press);
    }

    #[test]
    fn a_placed_call_once_reached_is_hung_up_like_any_other() {
        assert_eq!(shown().hang_up(), HangUp::PressThenHandsFree);
        let still_taking = Standing {
            errand: Some((Errand::Place, true)),
            ..shown()
        };
        assert_eq!(still_taking.hang_up(), HangUp::Press);
    }

    #[test]
    fn a_call_being_brought_here_is_hung_up_on_the_phone() {
        let bringing = Standing {
            errand: Some((Errand::Bring, true)),
            ..shown()
        };
        assert_eq!(bringing.hang_up(), HangUp::Press);
        let another = Standing {
            errand: Some((Errand::Bring, false)),
            ..shown()
        };
        assert_eq!(another.hang_up(), HangUp::Press);
        let unshown = Standing {
            errand: Some((Errand::Bring, false)),
            ..Standing::default()
        };
        assert_eq!(unshown.hang_up(), HangUp::Here);
    }

    #[test]
    fn a_call_the_laptop_just_hung_up_is_not_hung_up_again() {
        let closing = at(Shown {
            closing: true,
            ..Shown::default()
        });
        assert_eq!(closing.hang_up(), HangUp::Nothing);
    }
}
