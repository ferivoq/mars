use std::time::Duration;

use tokio::time;
use zbus::Connection;

use super::hands_free::Failure;
use super::lines::Found;
use super::transport;
use super::transport::Activation;
use super::transport::Sound;

const SOUND_WAIT: Duration = Duration::from_secs(3);
const ACTIVATE_WAIT: Duration = Duration::from_secs(2);
const ANSWER_SETTLE: Duration = Duration::from_secs(1);
const ERROR: &str = "error";

pub(super) async fn answer(bus: &Connection, found: &Found) -> Result<(), Failure> {
    if found.waiting {
        return Err(Failure::OnPhone);
    }
    let gateway = found.gateway.as_str();
    ready_for_sound(bus, gateway).await?;
    let mut states = transport::states(bus, gateway).await.map_err(|error| {
        log::warn!("the call sound can't be watched: {error}");
        Failure::Unreachable
    })?;
    match transport::activate(bus, gateway).await {
        Ok(Activation::Started) => {
            let coming =
                transport::sound_arrives(bus, &mut states, gateway, ACTIVATE_WAIT, Sound::Pending)
                    .await;
            if coming == Sound::Out {
                log::warn!("the call sound did not start before answering");
                return Err(Failure::Unreachable);
            }
        }
        Ok(Activation::Refused) => {
            log::info!("the call sound can't be started before answering; answering anyway");
        }
        Err(error) => {
            log::warn!("{error}");
            return Err(Failure::Unreachable);
        }
    }
    ready_for_sound(bus, gateway).await?;
    if let Err(error) = transport::call_of(bus, &found.call, "Answer").await {
        log::warn!("{error}");
        time::sleep(ANSWER_SETTLE).await;
        match transport::call_state(bus, &found.call).await.as_deref() {
            Some("active") => {}
            None | Some("disconnected") => return Err(Failure::Gone),
            Some(_) => return Err(Failure::Unreachable),
        }
    }
    let mut sound =
        transport::sound_arrives(bus, &mut states, gateway, SOUND_WAIT, Sound::Active).await;
    if sound == Sound::Out {
        if let Err(error) = transport::activate(bus, gateway).await {
            log::warn!("{error}");
        }
        sound =
            transport::sound_arrives(bus, &mut states, gateway, SOUND_WAIT, Sound::Active).await;
    }
    if sound == Sound::Active {
        Ok(())
    } else {
        Err(Failure::SoundStayed)
    }
}

async fn ready_for_sound(bus: &Connection, gateway: &str) -> Result<(), Failure> {
    match transport::state(bus, gateway).await.as_deref() {
        None | Some(ERROR) => {
            log::warn!("the hands-free sound link is not there, so the call is not answered here");
            return Err(Failure::Unreachable);
        }
        Some(_) => {}
    }
    if let Err(error) = transport::set_reject(bus, gateway, false).await {
        log::warn!("{error}");
        return Err(Failure::Unreachable);
    }
    if transport::rejects_sound(bus, gateway).await != Some(false) {
        log::warn!("the call sound is still refused, so the call is not answered here");
        return Err(Failure::Unreachable);
    }
    Ok(())
}
