use std::time::Duration;

use zbus::Connection;

use super::Actor;
use super::Reply;
use super::actions::Leaving;
use super::errand::Errand;
use super::errand::Whom;
use super::hands_free::Hold;
use super::server::NOT_HERE;
use super::transport;
use super::words;

const LONGEST_TONES: usize = 32;
const LEAVE_LIMIT: Duration = Duration::from_secs(3);

pub(super) fn tones_valid(tones: &str) -> bool {
    !tones.is_empty()
        && tones.len() <= LONGEST_TONES
        && tones
            .chars()
            .all(|tone| matches!(tone, '0'..='9' | '*' | '#' | 'A'..='D'))
}

async fn sound_away(bus: &Connection, gateway: &str) -> bool {
    let mut states = match transport::states(bus, gateway).await {
        Ok(states) => Some(states),
        Err(error) => {
            log::warn!("the call sound can't be watched: {error}");
            None
        }
    };
    if let Err(error) = transport::set_reject(bus, gateway, true).await {
        log::warn!("{error}");
        return false;
    }
    match states.as_mut() {
        Some(states) => transport::sound_leaves(bus, states, gateway, LEAVE_LIMIT).await,
        None => false,
    }
}

impl Actor {
    pub(super) fn send_tones(&self, tones: String, reply: Reply) {
        let Some(here) = &self.here else {
            reply.send(Err(NOT_HERE.to_owned())).ok();
            return;
        };
        if !tones_valid(&tones) {
            reply.send(Err(words::NOT_TONES.to_owned())).ok();
            return;
        }
        let (bus, gateway) = (self.bus.clone(), here.found.gateway.clone());
        tokio::spawn(async move {
            let sent = transport::send_tones(&bus, &gateway, &tones)
                .await
                .map_err(|error| {
                    log::warn!("{error}");
                    words::TONES_NOT_SENT.to_owned()
                });
            reply.send(sent).ok();
        });
    }

    pub(super) fn sound_to_phone(&mut self, reply: Reply) {
        if self.underway.is_some() {
            reply.send(Err(words::UNDER_WAY.to_owned())).ok();
            return;
        }
        let Some(here) = self.here.take() else {
            reply.send(Err(NOT_HERE.to_owned())).ok();
            return;
        };
        log::info!("{}: the call's sound goes back to the phone", here.device);
        let (bus, gateway) = (self.bus.clone(), here.found.gateway.clone());
        let (device, address, hold) = (here.device.clone(), here.address.clone(), here.hold);
        drop(here);
        let moved = async move {
            if hold != Hold::Made {
                if sound_away(&bus, &gateway).await {
                    reply.send(Ok(())).ok();
                    return Leaving { hold, waits: None };
                }
                log::warn!(
                    "the call's sound stayed on the laptop, so the hands-free link is dropped"
                );
            }
            Leaving {
                hold: Hold::Made,
                waits: Some(reply),
            }
        };
        self.drop_after(&device, &address, moved);
    }

    pub(super) fn bring(&mut self, reply: Reply) {
        let own = self.view().own;
        let whom =
            self.held
                .shown()
                .filter(|_| own.offers.bring)
                .map(|(device, call, device_name)| Whom {
                    device: device.to_owned(),
                    device_name: device_name.to_owned(),
                    call: call.clone(),
                });
        let started = whom.is_some_and(|whom| {
            log::info!("{}: bringing the call's sound here", whom.device);
            self.start(Errand::Bring, whom)
        });
        reply
            .send(
                started
                    .then_some(())
                    .ok_or_else(|| words::CANT_BRING.to_owned()),
            )
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keypad_tones_are_sent_and_at_most_32_at_a_time() {
        let longest = "9".repeat(32);
        let too_long = "9".repeat(33);
        for tones in [
            "0",
            "123",
            "*#",
            "ABCD",
            "0123456789*#ABCD",
            longest.as_str(),
        ] {
            assert!(tones_valid(tones), "{tones}");
        }
        for tones in [
            "",
            "a",
            "E",
            "1 2",
            "+1",
            "1,2",
            "\u{0661}",
            too_long.as_str(),
        ] {
            assert!(!tones_valid(tones), "{tones}");
        }
    }
}
