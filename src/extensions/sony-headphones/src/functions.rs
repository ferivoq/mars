use super::frame::Table;
use super::readings::Cells;
use super::readings::Slot;
use super::request::Gauge;
use super::request::Generation;

const WITH_A_SOURCE: [&str; 19] = [
    "sony-wh-1000xm2",
    "sony-wh-1000xm3",
    "sony-wh-1000xm4",
    "sony-wh-1000xm5",
    "sony-wh-1000xm6",
    "sony-wf-1000xm3",
    "sony-wf-1000xm4",
    "sony-wf-1000xm5",
    "sony-linkbuds",
    "sony-linkbuds-s",
    "sony-wf-c500",
    "sony-wf-c510",
    "sony-wf-c700n",
    "sony-wf-c710n",
    "sony-wh-ch720n",
    "sony-ult-wear-wh-ult900n",
    "sony-wf-sp800n",
    "sony-wi-sp600n",
    "sony-wi-c100",
];

mod v1 {
    pub(super) const BATTERY: u8 = 0x11;
    pub(super) const CODEC: u8 = 0x13;
    pub(super) const BATTERY_PAIR: u8 = 0x15;
    pub(super) const BATTERY_CASE: u8 = 0x18;
    pub(super) const VOICE_GUIDANCE: u8 = 0x39;
    pub(super) const EQ: u8 = 0x51;
    pub(super) const NOISE_AND_AMBIENT: u8 = 0x62;
    pub(super) const GENERAL_SETTING_LAST: u8 = 0xd3;
    pub(super) const UPSCALING: u8 = 0xe2;
    pub(super) const AUTO_POWER_OFF: u8 = 0xf4;
}

mod v2 {
    pub(super) const CODEC: u8 = 0x12;
    pub(super) const BATTERY: u8 = 0x20;
    pub(super) const BATTERY_PAIR: u8 = 0x21;
    pub(super) const BATTERY_CASE: u8 = 0x22;
    pub(super) const AUTO_POWER_OFF_WEARING: u8 = 0x25;
    pub(super) const WITH_THRESHOLD: u8 = 0x08;
    pub(super) const EQ: u8 = 0x50;
    pub(super) const NOISE_AND_AMBIENT: u8 = 0x6b;
    pub(super) const UPSCALING: u8 = 0xe2;
    pub(super) const PAUSE_ON_REMOVAL: u8 = 0xf1;
    pub(super) const SPEAK_TO_CHAT: u8 = 0xfc;
    pub(super) const VOICE_GUIDANCE: u8 = 0x41;
    pub(super) const VOICE_GUIDANCE_WITH_VOLUME: u8 = 0x42;
}

#[must_use]
pub(super) fn has_a_source(product: &str) -> bool {
    WITH_A_SOURCE.contains(&product)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Feature {
    Battery(Cells),
    About,
    Codec,
    Noise,
    Eq,
    Upscaling,
    AutoPowerOff,
    Switches(Slot),
    VoiceGuidance,
    VoiceGuidanceVolume,
    SpeakToChat,
    PauseWhenTakenOff,
}

impl Feature {
    #[must_use]
    pub(super) fn all() -> Vec<Feature> {
        let mut all: Vec<Feature> = Cells::ALL.into_iter().map(Feature::Battery).collect();
        all.extend([
            Feature::About,
            Feature::Codec,
            Feature::Noise,
            Feature::Eq,
            Feature::Upscaling,
            Feature::AutoPowerOff,
        ]);
        all.extend(Slot::all().map(Feature::Switches));
        all.extend([
            Feature::VoiceGuidance,
            Feature::VoiceGuidanceVolume,
            Feature::SpeakToChat,
            Feature::PauseWhenTakenOff,
        ]);
        all
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Functions {
    one: Option<Vec<u8>>,
    two: Option<Vec<u8>>,
}

impl Functions {
    pub(super) fn heard(&mut self, table: Table, listed: Vec<u8>) {
        match table {
            Table::One => self.one = Some(listed),
            Table::Two => self.two = Some(listed),
        }
    }

    #[must_use]
    pub(super) fn known(&self) -> bool {
        self.one.is_some()
    }

    fn one(&self, function: u8) -> bool {
        let listed = self.one.as_ref();
        listed.is_some_and(|listed| listed.contains(&function))
    }

    fn two(&self, function: u8) -> bool {
        let listed = self.two.as_ref();
        listed.is_some_and(|listed| listed.contains(&function))
    }

    #[must_use]
    pub(super) fn gauge(&self, generation: Generation, cells: Cells) -> Option<Gauge> {
        match generation {
            Generation::V1 => {
                let function = match cells {
                    Cells::Single => v1::BATTERY,
                    Cells::Pair => v1::BATTERY_PAIR,
                    Cells::Case => v1::BATTERY_CASE,
                };
                self.one(function).then_some(Gauge::V1(cells))
            }
            Generation::V2 => {
                let function = match cells {
                    Cells::Single => v2::BATTERY,
                    Cells::Pair => v2::BATTERY_PAIR,
                    Cells::Case => v2::BATTERY_CASE,
                };
                let plain = self.one(function);
                let with_threshold = !plain && self.one(function | v2::WITH_THRESHOLD);
                (plain || with_threshold).then_some(Gauge::V2 {
                    cells,
                    with_threshold,
                })
            }
        }
    }

    #[must_use]
    pub(super) fn has(&self, generation: Generation, feature: Feature) -> bool {
        match (generation, feature) {
            (_, Feature::Battery(cells)) => self.gauge(generation, cells).is_some(),
            (_, Feature::About) => true,
            (Generation::V1, feature) => self.has_on_v1(feature),
            (Generation::V2, feature) => self.has_on_v2(feature),
        }
    }

    fn has_on_v1(&self, feature: Feature) -> bool {
        match feature {
            Feature::Codec => self.one(v1::CODEC),
            Feature::Noise => self.one(v1::NOISE_AND_AMBIENT),
            Feature::Eq => self.one(v1::EQ),
            Feature::Upscaling => self.one(v1::UPSCALING),
            Feature::AutoPowerOff => self.one(v1::AUTO_POWER_OFF),
            Feature::Switches(slot) => {
                slot.wire() <= v1::GENERAL_SETTING_LAST && self.one(slot.wire())
            }
            Feature::VoiceGuidance => self.one(v1::VOICE_GUIDANCE),
            Feature::Battery(_)
            | Feature::About
            | Feature::VoiceGuidanceVolume
            | Feature::SpeakToChat
            | Feature::PauseWhenTakenOff => false,
        }
    }

    fn has_on_v2(&self, feature: Feature) -> bool {
        match feature {
            Feature::Codec => self.one(v2::CODEC),
            Feature::Noise => self.one(v2::NOISE_AND_AMBIENT),
            Feature::Eq => self.one(v2::EQ),
            Feature::Upscaling => self.one(v2::UPSCALING),
            Feature::AutoPowerOff => self.one(v2::AUTO_POWER_OFF_WEARING),
            Feature::Switches(slot) => self.one(slot.wire()),
            Feature::VoiceGuidance => {
                self.two(v2::VOICE_GUIDANCE) || self.two(v2::VOICE_GUIDANCE_WITH_VOLUME)
            }
            Feature::VoiceGuidanceVolume => self.two(v2::VOICE_GUIDANCE_WITH_VOLUME),
            Feature::SpeakToChat => self.one(v2::SPEAK_TO_CHAT),
            Feature::PauseWhenTakenOff => self.one(v2::PAUSE_ON_REMOVAL),
            Feature::Battery(_) | Feature::About => false,
        }
    }
}

#[cfg(test)]
mod tests;
