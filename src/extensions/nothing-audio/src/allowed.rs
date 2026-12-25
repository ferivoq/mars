use thiserror::Error;

use super::frame;
use super::frame::HOST_CONTROL;
use super::noise::NoiseMode;

pub(super) const ASK_RING: u16 = 0xc002;
pub(super) const ASK_DEVICE_INFO: u16 = 0xc006;
pub(super) const ASK_BATTERY: u16 = 0xc007;
pub(super) const ASK_IN_EAR: u16 = 0xc00e;
pub(super) const ASK_NOISE: u16 = 0xc01e;
pub(super) const ASK_LOW_LATENCY: u16 = 0xc041;
pub(super) const ASK_FIRMWARE: u16 = 0xc042;
pub(super) const ASK_BASS: u16 = 0xc04e;
pub(super) const ASK_PRESET: u16 = 0xc050;
pub(super) const SET_RING: u16 = 0xf002;
pub(super) const SET_IN_EAR: u16 = 0xf004;
pub(super) const SET_NOISE: u16 = 0xf00f;
pub(super) const SET_PRESET: u16 = 0xf01d;
pub(super) const SET_LOW_LATENCY: u16 = 0xf040;
pub(super) const SET_BASS: u16 = 0xf051;

pub(super) const LEFT: u8 = 0x02;
pub(super) const RIGHT: u8 = 0x03;
pub(super) const LATENCY_ON: u8 = 0x01;
pub(super) const LATENCY_OFF: u8 = 0x02;
pub(super) const PRESET_FIRST: u8 = 1;
pub(super) const PRESET_LAST: u8 = 7;
pub(super) const BASS_WIRE_PER_STEP: u8 = 2;
pub(super) const BASS_STEPS: u8 = 5;
pub(super) const NOISE_MODE_KIND: u8 = 0x01;
pub(super) const IN_EAR_LEAD: [u8; 2] = [0x01, 0x01];

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{command:#06x} with {payload_bytes} payload bytes is never sent to the accessory")]
pub(super) struct NeverSent {
    pub command: u16,
    pub payload_bytes: usize,
}

fn is_switch(byte: u8) -> bool {
    byte <= 1
}

fn is_bass_level(byte: u8) -> bool {
    byte != 0 && byte.is_multiple_of(BASS_WIRE_PER_STEP) && byte <= BASS_WIRE_PER_STEP * BASS_STEPS
}

#[must_use]
pub(super) fn allowed(command: u16, payload: &[u8]) -> bool {
    match command {
        ASK_RING | ASK_DEVICE_INFO | ASK_BATTERY | ASK_IN_EAR | ASK_NOISE | ASK_LOW_LATENCY
        | ASK_FIRMWARE | ASK_BASS | ASK_PRESET => payload.is_empty(),
        SET_RING => matches!(payload, [on] | [LEFT | RIGHT, on] if is_switch(*on)),
        SET_IN_EAR => {
            matches!(payload, [lead @ .., on] if *lead == IN_EAR_LEAD && is_switch(*on))
        }
        SET_NOISE => {
            matches!(payload, [NOISE_MODE_KIND, mode, 0] if NoiseMode::of_wire(*mode).is_some())
        }
        SET_PRESET => matches!(payload, [PRESET_FIRST..=PRESET_LAST, 0]),
        SET_LOW_LATENCY => matches!(payload, [LATENCY_ON | LATENCY_OFF]),
        SET_BASS => matches!(payload, [on, level] if is_switch(*on) && is_bass_level(*level)),
        _ => false,
    }
}

pub(super) fn sendable(command: u16, payload: &[u8]) -> Result<(), NeverSent> {
    if allowed(command, payload) {
        Ok(())
    } else {
        Err(NeverSent {
            command,
            payload_bytes: payload.len(),
        })
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    match frame::the_one_frame_in(bytes) {
        Some(frame) => frame.control != HOST_CONTROL || !allowed(frame.command, &frame.payload),
        None => true,
    }
}

#[cfg(test)]
mod tests;
