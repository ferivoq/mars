use super::Marshall;
use crate::characteristic::Characteristic;
use crate::equalizer::Equalizer;
use crate::pick;
use crate::preservation;
use crate::stack::Stack;
use crate::two_band::TwoBand;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Controls {
    pub tone: Option<u8>,
    pub noise: Option<u8>,
    pub bands: Option<TwoBand>,
    pub equalizer: Option<Equalizer>,
    pub placement: Option<u8>,
    pub preserved: Option<u8>,
    pub stack: Option<Stack>,
    pub night_mode: Option<bool>,
    pub touch_lock: Option<bool>,
}

impl Controls {
    #[must_use]
    pub(super) fn is_empty(self) -> bool {
        self == Controls::default()
    }
}

impl Marshall {
    #[must_use]
    pub(super) fn controls(&self) -> Controls {
        let held = |characteristic| self.readings.value(characteristic);
        let sole = |characteristic| held(characteristic).and_then(pick::sole);
        let flag = |characteristic| held(characteristic).and_then(pick::flag);
        Controls {
            tone: sole(Characteristic::Tone),
            noise: sole(Characteristic::Noise),
            bands: held(Characteristic::TwoBand).and_then(TwoBand::read),
            equalizer: held(Characteristic::Equalizer).and_then(Equalizer::read),
            placement: sole(Characteristic::Placement),
            preserved: held(Characteristic::Preservation).and_then(preservation::level),
            stack: held(Characteristic::Stack).and_then(Stack::read),
            night_mode: flag(Characteristic::NightMode),
            touch_lock: flag(Characteristic::TouchLock),
        }
    }
}
