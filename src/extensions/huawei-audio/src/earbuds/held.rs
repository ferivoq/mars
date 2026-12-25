use crate::gesture::Gesture;
use crate::gesture::Side;
use crate::request::NoiseMode;
use crate::request::Setting;
use crate::switch::Switch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NoiseHeld {
    pub mode: u8,
    pub anc_level: Option<u8>,
    pub awareness_level: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EqualizerHeld {
    pub preset: Option<u8>,
    pub offered: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GestureHeld {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub offered: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    pub noise: Option<NoiseHeld>,
    pub equalizer: Option<EqualizerHeld>,
    pub gestures: Vec<(Gesture, GestureHeld)>,
    pub switches: Vec<(Switch, bool)>,
}

impl Held {
    #[must_use]
    pub(super) fn gesture(&self, gesture: Gesture) -> Option<&GestureHeld> {
        let mut gestures = self.gestures.iter();
        let (_, held) = gestures.find(|(listed, _)| *listed == gesture)?;
        Some(held)
    }

    #[must_use]
    pub(super) fn switch(&self, switch: Switch) -> Option<bool> {
        let mut switches = self.switches.iter();
        let (_, on) = switches.find(|(listed, _)| *listed == switch)?;
        Some(*on)
    }

    pub(super) fn noise_heard(&mut self, mode: u8, level: u8) {
        let before = self.noise;
        let mut noise = NoiseHeld {
            mode,
            anc_level: before.and_then(|held| held.anc_level),
            awareness_level: before.and_then(|held| held.awareness_level),
        };
        match NoiseMode::of_code(mode) {
            Some(NoiseMode::Anc) => noise.anc_level = Some(level),
            Some(NoiseMode::Awareness) => noise.awareness_level = Some(level),
            Some(NoiseMode::Off) | None => {}
        }
        self.noise = Some(noise);
    }

    pub(super) fn gesture_heard(&mut self, gesture: Gesture, held: GestureHeld) {
        self.gestures.retain(|(listed, _)| *listed != gesture);
        self.gestures.push((gesture, held));
    }

    pub(super) fn switch_heard(&mut self, switch: Switch, on: bool) {
        self.switches.retain(|(listed, _)| *listed != switch);
        self.switches.push((switch, on));
    }

    pub(super) fn hold(&mut self, setting: Setting) {
        match setting {
            Setting::Noise { mode, level } => self.hold_noise(mode, level),
            Setting::Equalizer(preset) => {
                if let Some(equalizer) = &mut self.equalizer {
                    equalizer.preset = Some(preset);
                }
            }
            Setting::Gesture {
                gesture,
                side,
                code,
            } => self.hold_gesture(gesture, side, code),
            Setting::Switch(switch, on) => self.switch_heard(switch, on),
        }
    }

    pub(super) fn put_back(&mut self, setting: Setting, before: &Held) {
        match setting {
            Setting::Noise { .. } => self.noise = before.noise,
            Setting::Equalizer(_) => self.equalizer.clone_from(&before.equalizer),
            Setting::Gesture { gesture, side, .. } => {
                if let Some(before) = before.gesture(gesture) {
                    self.put_gesture_back(gesture, side, before);
                }
            }
            Setting::Switch(switch, _) => {
                if let Some(on) = before.switch(switch) {
                    self.switch_heard(switch, on);
                }
            }
        }
    }

    fn hold_noise(&mut self, mode: NoiseMode, level: Option<u8>) {
        let Some(noise) = &mut self.noise else {
            return;
        };
        noise.mode = mode.code();
        match (mode, level) {
            (NoiseMode::Anc, Some(level)) => noise.anc_level = Some(level),
            (NoiseMode::Awareness, Some(level)) => noise.awareness_level = Some(level),
            (NoiseMode::Off, _) | (_, None) => {}
        }
    }

    fn hold_gesture(&mut self, gesture: Gesture, side: Side, code: u8) {
        let Some(held) = self.gesture_to_change(gesture) else {
            return;
        };
        if side != Side::Right {
            held.left = Some(code);
        }
        if side != Side::Left {
            held.right = Some(code);
        }
    }

    fn put_gesture_back(&mut self, gesture: Gesture, side: Side, before: &GestureHeld) {
        let Some(held) = self.gesture_to_change(gesture) else {
            return;
        };
        if side != Side::Right {
            held.left = before.left;
        }
        if side != Side::Left {
            held.right = before.right;
        }
    }

    fn gesture_to_change(&mut self, gesture: Gesture) -> Option<&mut GestureHeld> {
        let mut gestures = self.gestures.iter_mut();
        let (_, held) = gestures.find(|(listed, _)| *listed == gesture)?;
        Some(held)
    }
}
