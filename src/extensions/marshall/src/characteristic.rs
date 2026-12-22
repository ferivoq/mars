const TONE_NEW: &str = "00000025-1337-1dea-feed-c0ffee70c0de";
const TONE_OLD: &str = "0000aa33-0000-1000-8000-00805f9b34fb";
const STACK_NEW: &str = "0000001c-1337-1dea-feed-c0ffee70c0de";
const STACK_OLD: &str = "0000aa2a-0000-1000-8000-00805f9b34fb";
const NOISE_NEW: &str = "00000013-1337-1dea-feed-c0ffee70c0de";
const NOISE_OLD: &str = "0000aa20-0000-1000-8000-00805f9b34fb";
const TRANSPARENCY_NEW: &str = "00000019-1337-1dea-feed-c0ffee70c0de";
const TRANSPARENCY_OLD: &str = "0000aa27-0000-1000-8000-00805f9b34fb";
const CANCELLING_NEW: &str = "0000001a-1337-1dea-feed-c0ffee70c0de";
const CANCELLING_OLD: &str = "0000aa28-0000-1000-8000-00805f9b34fb";
const TWO_BAND_NEW: &str = "0000000f-1337-1dea-feed-c0ffee70c0de";
const TWO_BAND_OLD: &str = "0000aa16-0000-1000-8000-00805f9b34fb";
const EQUALIZER_NEW: &str = "00000017-1337-1dea-feed-c0ffee70c0de";
const EQUALIZER_OLD: &str = "0000aa25-0000-1000-8000-00805f9b34fb";
const CUSTOM_EQ_NEW: &str = "00000018-1337-1dea-feed-c0ffee70c0de";
const CUSTOM_EQ_OLD: &str = "0000aa26-0000-1000-8000-00805f9b34fb";
const PLACEMENT_NEW: &str = "0000001e-1337-1dea-feed-c0ffee70c0de";
const PLACEMENT_OLD: &str = "0000aa2c-0000-1000-8000-00805f9b34fb";
const NIGHT_MODE_NEW: &str = "0000001f-1337-1dea-feed-c0ffee70c0de";
const NIGHT_MODE_OLD: &str = "0000aa2d-0000-1000-8000-00805f9b34fb";
const TOUCH_LOCK_NEW: &str = "00000014-1337-1dea-feed-c0ffee70c0de";
const TOUCH_LOCK_OLD: &str = "0000aa21-0000-1000-8000-00805f9b34fb";
const PRESERVATION_NEW: &str = "0000002f-1337-1dea-feed-c0ffee70c0de";
const BATTERY_LEVEL: &str = "00002a19-0000-1000-8000-00805f9b34fb";
const RIGHT_BATTERY_LEVEL: &str = "7a573e5d-9330-4d9b-8660-63c33fc50001";
const LEFT_BATTERY_LEVEL: &str = "7a573e5d-9330-4d9b-8660-63c33fc50002";
const CASE_BATTERY_LEVEL: &str = "7a573e5d-9330-4d9b-8660-63c33fc50003";
const FIRMWARE_REVISION: &str = "00002a26-0000-1000-8000-00805f9b34fb";
const MODEL_NUMBER: &str = "00002a24-0000-1000-8000-00805f9b34fb";

pub(super) const USED: &[&str] = &[
    TONE_NEW,
    TONE_OLD,
    STACK_NEW,
    STACK_OLD,
    NOISE_NEW,
    NOISE_OLD,
    TRANSPARENCY_NEW,
    TRANSPARENCY_OLD,
    CANCELLING_NEW,
    CANCELLING_OLD,
    TWO_BAND_NEW,
    TWO_BAND_OLD,
    EQUALIZER_NEW,
    EQUALIZER_OLD,
    CUSTOM_EQ_NEW,
    CUSTOM_EQ_OLD,
    PLACEMENT_NEW,
    PLACEMENT_OLD,
    NIGHT_MODE_NEW,
    NIGHT_MODE_OLD,
    TOUCH_LOCK_NEW,
    TOUCH_LOCK_OLD,
    PRESERVATION_NEW,
    BATTERY_LEVEL,
    RIGHT_BATTERY_LEVEL,
    LEFT_BATTERY_LEVEL,
    CASE_BATTERY_LEVEL,
    FIRMWARE_REVISION,
    MODEL_NUMBER,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Characteristic {
    Tone,
    Stack,
    Noise,
    Transparency,
    Cancelling,
    TwoBand,
    Equalizer,
    CustomEq,
    Placement,
    NightMode,
    TouchLock,
    Preservation,
    Battery,
    RightBattery,
    LeftBattery,
    CaseBattery,
    Firmware,
    Model,
}

impl Characteristic {
    pub(super) const COUNT: usize = 18;
    pub(super) const ALL: [Characteristic; Characteristic::COUNT] = [
        Characteristic::Tone,
        Characteristic::Stack,
        Characteristic::Noise,
        Characteristic::Transparency,
        Characteristic::Cancelling,
        Characteristic::TwoBand,
        Characteristic::Equalizer,
        Characteristic::CustomEq,
        Characteristic::Placement,
        Characteristic::NightMode,
        Characteristic::TouchLock,
        Characteristic::Preservation,
        Characteristic::Battery,
        Characteristic::RightBattery,
        Characteristic::LeftBattery,
        Characteristic::CaseBattery,
        Characteristic::Firmware,
        Characteristic::Model,
    ];

    pub(super) const BATTERY_PARTS: [Characteristic; 3] = [
        Characteristic::RightBattery,
        Characteristic::LeftBattery,
        Characteristic::CaseBattery,
    ];

    #[must_use]
    pub(super) const fn uuids(self) -> &'static [&'static str] {
        match self {
            Characteristic::Tone => &[TONE_NEW, TONE_OLD],
            Characteristic::Stack => &[STACK_NEW, STACK_OLD],
            Characteristic::Noise => &[NOISE_NEW, NOISE_OLD],
            Characteristic::Transparency => &[TRANSPARENCY_NEW, TRANSPARENCY_OLD],
            Characteristic::Cancelling => &[CANCELLING_NEW, CANCELLING_OLD],
            Characteristic::TwoBand => &[TWO_BAND_NEW, TWO_BAND_OLD],
            Characteristic::Equalizer => &[EQUALIZER_NEW, EQUALIZER_OLD],
            Characteristic::CustomEq => &[CUSTOM_EQ_NEW, CUSTOM_EQ_OLD],
            Characteristic::Placement => &[PLACEMENT_NEW, PLACEMENT_OLD],
            Characteristic::NightMode => &[NIGHT_MODE_NEW, NIGHT_MODE_OLD],
            Characteristic::TouchLock => &[TOUCH_LOCK_NEW, TOUCH_LOCK_OLD],
            Characteristic::Preservation => &[PRESERVATION_NEW],
            Characteristic::Battery => &[BATTERY_LEVEL],
            Characteristic::RightBattery => &[RIGHT_BATTERY_LEVEL],
            Characteristic::LeftBattery => &[LEFT_BATTERY_LEVEL],
            Characteristic::CaseBattery => &[CASE_BATTERY_LEVEL],
            Characteristic::Firmware => &[FIRMWARE_REVISION],
            Characteristic::Model => &[MODEL_NUMBER],
        }
    }

    #[must_use]
    pub(super) const fn is_written(self) -> bool {
        !matches!(
            self,
            Characteristic::Battery
                | Characteristic::RightBattery
                | Characteristic::LeftBattery
                | Characteristic::CaseBattery
                | Characteristic::Firmware
                | Characteristic::Model
        )
    }

    #[must_use]
    pub(super) const fn never_changes(self) -> bool {
        matches!(self, Characteristic::Firmware | Characteristic::Model)
    }

    #[must_use]
    pub(super) const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub(super) fn by_uuid(uuid: &str) -> Option<Characteristic> {
        let mut all = Characteristic::ALL.into_iter();
        all.find(|characteristic| {
            let mut own = characteristic.uuids().iter();
            own.any(|own| own.eq_ignore_ascii_case(uuid))
        })
    }
}

#[cfg(test)]
mod tests;
