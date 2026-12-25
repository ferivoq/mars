use super::about::About;
use super::battery::Battery;
use super::frame::Frame;
use super::frame::Id;
use super::gesture::Gesture;
use super::ids;
use super::request::NoiseMode;
use super::switch::Switch;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const OFFERED: u8 = 3;
const NOISE_HELD: u8 = 1;
const NOISE_ANSWER: u8 = 2;
const NOISE_MODE_CHANGED: u8 = 1;
const AUTO_PAUSE_HELD: u8 = 1;
const SWITCH_HELD: u8 = 2;
const PRESET_HELD: u8 = 2;
const GESTURE_ANSWERS: [u8; 2] = [3, 6];
const RESULT: u8 = 0x7f;
const RESULT_DONE: [u8; 4] = [0x00, 0x01, 0x86, 0xa0];
const ANSWER_DONE: u8 = 0;
const ANSWER_NOT_WORN: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Done,
    NotWorn,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Battery(Battery),
    About(About),
    Noise {
        mode: u8,
        level: u8,
    },
    NoiseModeChanged,
    Switch(Switch, bool),
    Equalizer {
        held: Option<u8>,
        offered: Vec<u8>,
    },
    Gesture {
        gesture: Gesture,
        left: Option<u8>,
        right: Option<u8>,
        offered: Vec<u8>,
    },
    Answered {
        write: Id,
        outcome: Outcome,
    },
}

impl Heard {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame, single_battery: bool) -> Option<Heard> {
        let id = frame.id;
        if id == ids::BATTERY_READ || id == ids::BATTERY_CHANGED {
            Battery::in_frame(frame, single_battery).map(Heard::Battery)
        } else if id == ids::ABOUT_READ {
            Some(Heard::About(About::in_frame(frame)))
        } else if id == ids::NOISE_READ {
            noise_in(frame)
        } else if id == ids::STATE_CHANGED {
            let mode = frame.byte(NOISE_MODE_CHANGED)?;
            NoiseMode::of_code(mode).map(|_| Heard::NoiseModeChanged)
        } else if id == ids::EQUALIZER_READ {
            equalizer_in(frame)
        } else if let Some(gesture) = Gesture::ALL
            .into_iter()
            .find(|gesture| gesture.read_id() == id)
        {
            gesture_in(gesture, frame)
        } else {
            switch_in(frame).or_else(|| answer_in(frame))
        }
    }
}

fn noise_in(frame: &Frame) -> Option<Heard> {
    match frame.value(NOISE_HELD)? {
        &[level, mode] => Some(Heard::Noise { mode, level }),
        _ => None,
    }
}

fn equalizer_in(frame: &Frame) -> Option<Heard> {
    let offered = frame.value(OFFERED)?.to_vec();
    Some(Heard::Equalizer {
        held: frame.byte(PRESET_HELD),
        offered,
    })
}

fn gesture_in(gesture: Gesture, frame: &Frame) -> Option<Heard> {
    let offered = frame.value(OFFERED)?.to_vec();
    Some(Heard::Gesture {
        gesture,
        left: frame.byte(LEFT),
        right: frame.byte(RIGHT),
        offered,
    })
}

fn switch_in(frame: &Frame) -> Option<Heard> {
    let id = frame.id;
    let (switch, tag) = if id == ids::AUTO_PAUSE_READ {
        (Switch::AutoPause, AUTO_PAUSE_HELD)
    } else if id == ids::LOW_LATENCY {
        (Switch::LowLatency, SWITCH_HELD)
    } else if id == ids::SOUND_QUALITY_READ {
        (Switch::SoundQuality, SWITCH_HELD)
    } else {
        return None;
    };
    match frame.byte(tag)? {
        0 => Some(Heard::Switch(switch, false)),
        1 => Some(Heard::Switch(switch, true)),
        _ => None,
    }
}

fn answer_in(frame: &Frame) -> Option<Heard> {
    let id = frame.id;
    let outcome = if let Some(result) = frame.value(RESULT) {
        done_or_refused(result == RESULT_DONE)
    } else if id == ids::NOISE_WRITE {
        match frame.byte(NOISE_ANSWER)? {
            ANSWER_DONE => Outcome::Done,
            ANSWER_NOT_WORN => Outcome::NotWorn,
            _ => Outcome::Refused,
        }
    } else if id == ids::SOUND_QUALITY_WRITE {
        frame.byte(SWITCH_HELD).map(|_| Outcome::Done)?
    } else if Gesture::ALL
        .into_iter()
        .any(|gesture| gesture.write_id() == id)
    {
        let mut answers = GESTURE_ANSWERS.into_iter();
        let answer = answers.find_map(|tag| frame.byte(tag))?;
        done_or_refused(answer == ANSWER_DONE)
    } else {
        return None;
    };
    Some(Heard::Answered { write: id, outcome })
}

fn done_or_refused(done: bool) -> Outcome {
    if done {
        Outcome::Done
    } else {
        Outcome::Refused
    }
}

#[cfg(test)]
mod tests;
