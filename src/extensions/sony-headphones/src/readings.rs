use mars_ext_accessory::Battery;
use mars_ext_accessory::Cell;

use super::heard::Heard;
use super::noise::Noise;
use super::request::EqValues;

const LEVEL_AT_MOST: u8 = 100;
const SLOT_WIRES: [u8; 4] = [0xd1, 0xd2, 0xd3, 0xd4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cells {
    Single,
    Pair,
    Case,
}

impl Cells {
    pub(super) const ALL: [Cells; 3] = [Cells::Single, Cells::Pair, Cells::Case];

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            Cells::Single => 0x00,
            Cells::Pair => 0x01,
            Cells::Case => 0x02,
        }
    }

    #[must_use]
    pub(super) fn from_wire(wire: u8) -> Option<Cells> {
        Cells::ALL.into_iter().find(|cells| cells.wire() == wire)
    }
}

#[must_use]
pub(super) fn cell_present(level: u8, charging: bool) -> Option<Cell> {
    let within = (1..=LEVEL_AT_MOST).contains(&level);
    within.then_some(Cell { level, charging })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot(u8);

impl Slot {
    pub(super) fn all() -> impl Iterator<Item = Slot> {
        SLOT_WIRES.into_iter().map(Slot)
    }

    #[must_use]
    pub(super) fn from_wire(wire: u8) -> Option<Slot> {
        SLOT_WIRES.contains(&wire).then_some(Slot(wire))
    }

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Named {
    TouchControls,
    CaptureVoice,
    Multipoint,
}

impl Named {
    pub(super) const SWITCHES: [Named; 2] = [Named::TouchControls, Named::CaptureVoice];

    #[must_use]
    pub(super) fn from_name(name: &[u8]) -> Option<Named> {
        match name {
            b"TOUCH_PANEL_SETTING" => Some(Named::TouchControls),
            b"SIDETONE_SETTING" => Some(Named::CaptureVoice),
            b"MULTIPOINT_SETTING" => Some(Named::Multipoint),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Named::TouchControls => "touch_controls",
            Named::CaptureVoice => "capture_voice",
            Named::Multipoint => "multipoint",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EqOffer {
    pub values: usize,
    pub steps: u8,
    pub presets: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Eq {
    pub preset: u8,
    pub values: EqValues,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Readings {
    pub model_name: Option<String>,
    pub firmware: Option<String>,
    pub battery: Battery,
    pub codec: Option<u8>,
    pub noise: Option<Noise>,
    pub eq_offer: Option<EqOffer>,
    pub eq: Option<Eq>,
    pub upscaling: Option<bool>,
    pub auto_power_off_offer: Option<Vec<u8>>,
    pub auto_power_off: Option<u8>,
    pub switch_names: Vec<(Slot, Named)>,
    pub switches: Vec<(Slot, bool)>,
    pub voice_guidance: Option<bool>,
    pub voice_guidance_volume: Option<i8>,
    pub speak_to_chat: Option<bool>,
    pub speak_to_chat_tuning: Option<(u8, u8)>,
    pub pause_when_taken_off: Option<bool>,
}

impl Readings {
    pub(super) fn hold(&mut self, heard: Heard) {
        match heard {
            Heard::ModelName(name) => self.model_name = Some(name),
            Heard::Firmware(version) => self.firmware = Some(version),
            Heard::BatterySingle(cell) => self.battery.single = cell,
            Heard::BatteryCase(cell) => self.battery.case = cell,
            Heard::BatteryPair { left, right } => {
                self.battery.left = left;
                self.battery.right = right;
            }
            Heard::Codec(codec) => self.codec = Some(codec),
            Heard::Noise(noise) => self.noise = noise,
            Heard::EqOffer(offer) => self.eq_offer = Some(offer),
            Heard::Eq(eq) => self.eq = eq,
            Heard::Upscaling(on) => self.upscaling = Some(on),
            Heard::AutoPowerOffOffer(codes) => self.auto_power_off_offer = Some(codes),
            Heard::AutoPowerOff(code) => self.auto_power_off = Some(code),
            Heard::SwitchName(slot, named) => {
                self.switch_names.retain(|(held, _)| *held != slot);
                self.switch_names.extend(named.map(|named| (slot, named)));
            }
            Heard::Switch(slot, on) => {
                self.switches.retain(|(held, _)| *held != slot);
                self.switches.push((slot, on));
            }
            Heard::VoiceGuidance(on) => self.voice_guidance = Some(on),
            Heard::VoiceGuidanceVolume(volume) => self.voice_guidance_volume = Some(volume),
            Heard::SpeakToChat(on) => self.speak_to_chat = Some(on),
            Heard::SpeakToChatTuning {
                sensitivity,
                timeout,
            } => self.speak_to_chat_tuning = Some((sensitivity, timeout)),
            Heard::PauseWhenTakenOff(on) => self.pause_when_taken_off = Some(on),
            Heard::Protocol { .. } | Heard::OtherGeneration | Heard::Functions(..) => {}
        }
    }

    #[must_use]
    pub(super) fn slot_of(&self, named: Named) -> Option<Slot> {
        let mut names = self.switch_names.iter();
        names
            .find(|(_, held)| *held == named)
            .map(|(slot, _)| *slot)
    }

    #[must_use]
    pub(super) fn switch(&self, named: Named) -> Option<bool> {
        let slot = self.slot_of(named)?;
        let mut values = self.switches.iter();
        values.find(|(held, _)| *held == slot).map(|(_, on)| *on)
    }
}
