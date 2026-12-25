use mars_ext_accessory::choices::Choice;

const MODE_BYTES_AT_MOST: usize = 7;
const AMBIENT_AT: usize = 0;
const SCENE_AT: usize = 1;
const STRENGTHS_AT: usize = 1;
const TRANSPARENCY_AT: usize = 2;
const ANC_KIND_AT: usize = 3;
const WIND_AT: usize = 4;
const MANUAL_STRENGTH_SHIFT: u32 = 4;
const ADAPTIVE_STRENGTH_BITS: u8 = 0x0f;
const WIND_REDUCTION_BIT: u8 = 0x01;
const ANC_KIND_MANUAL: u8 = 0;
const ANC_KIND_ADAPTIVE: u8 = 1;
const FULLY_TRANSPARENT: u8 = 0;
const VOCAL_MODE: u8 = 1;

pub(super) const AMBIENT_ANC: u8 = 0;
pub(super) const AMBIENT_TRANSPARENCY: u8 = 1;
const AMBIENT_NORMAL: u8 = 2;

pub(super) const AMBIENT: &[Choice<u8>] = &[
    Choice::new(AMBIENT_ANC, "anc", "Noise cancellation"),
    Choice::new(AMBIENT_TRANSPARENCY, "transparency", "Transparency"),
    Choice::new(AMBIENT_NORMAL, "normal", "Normal"),
];

pub(super) const SCENES: &[Choice<u8>] = &[
    Choice::new(0, "transport", "Transport"),
    Choice::new(1, "outdoor", "Outdoor"),
    Choice::new(2, "indoor", "Indoor"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModeLayout {
    LifeQ30,
    Liberty3Pro,
    Liberty4Nc,
}

impl ModeLayout {
    pub(super) const ALL: &'static [ModeLayout] = &[
        ModeLayout::LifeQ30,
        ModeLayout::Liberty3Pro,
        ModeLayout::Liberty4Nc,
    ];

    #[must_use]
    pub(super) fn body_bytes(self) -> usize {
        match self {
            ModeLayout::LifeQ30 => 4,
            ModeLayout::Liberty3Pro => 6,
            ModeLayout::Liberty4Nc => 7,
        }
    }

    fn has_strengths(self) -> bool {
        match self {
            ModeLayout::LifeQ30 => false,
            ModeLayout::Liberty3Pro | ModeLayout::Liberty4Nc => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SoundModes {
    layout: ModeLayout,
    bytes: [u8; MODE_BYTES_AT_MOST],
}

impl SoundModes {
    #[must_use]
    pub(super) fn read(layout: ModeLayout, from: &[u8]) -> Option<SoundModes> {
        let held = from.get(..layout.body_bytes())?;
        let mut bytes = [0; MODE_BYTES_AT_MOST];
        bytes[..held.len()].copy_from_slice(held);
        Some(SoundModes { layout, bytes })
    }

    #[must_use]
    pub(super) fn body(&self) -> &[u8] {
        &self.bytes[..self.layout.body_bytes()]
    }

    #[must_use]
    pub(super) fn ambient(self) -> u8 {
        self.bytes[AMBIENT_AT]
    }

    #[must_use]
    pub(super) fn scene(self) -> Option<u8> {
        let has_scenes = !self.layout.has_strengths();
        (has_scenes && self.cancels_noise()).then_some(self.bytes[SCENE_AT])
    }

    #[must_use]
    pub(super) fn adaptive(self) -> Option<bool> {
        if !self.layout.has_strengths() || !self.cancels_noise() {
            return None;
        }
        match self.bytes[ANC_KIND_AT] {
            ANC_KIND_MANUAL => Some(false),
            ANC_KIND_ADAPTIVE => Some(true),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn manual_strength(self) -> Option<u8> {
        let adaptive = self.adaptive()?;
        (!adaptive).then_some(self.bytes[STRENGTHS_AT] >> MANUAL_STRENGTH_SHIFT)
    }

    #[must_use]
    pub(super) fn vocal(self) -> Option<bool> {
        if !self.layout.has_strengths() || self.ambient() != AMBIENT_TRANSPARENCY {
            return None;
        }
        match self.bytes[TRANSPARENCY_AT] {
            FULLY_TRANSPARENT => Some(false),
            VOCAL_MODE => Some(true),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn wind_reduction(self) -> Option<bool> {
        let lets_sound_through = self.ambient() == AMBIENT_TRANSPARENCY;
        let in_use = self.layout.has_strengths() && (self.cancels_noise() || lets_sound_through);
        in_use.then_some(self.bytes[WIND_AT] & WIND_REDUCTION_BIT != 0)
    }

    #[must_use]
    pub(super) fn with_ambient(self, ambient: u8) -> SoundModes {
        self.with(AMBIENT_AT, ambient)
    }

    #[must_use]
    pub(super) fn with_scene(self, scene: u8) -> SoundModes {
        self.with(SCENE_AT, scene)
    }

    #[must_use]
    pub(super) fn with_adaptive(self, adaptive: bool) -> SoundModes {
        let kind = if adaptive {
            ANC_KIND_ADAPTIVE
        } else {
            ANC_KIND_MANUAL
        };
        self.with(ANC_KIND_AT, kind)
    }

    #[must_use]
    pub(super) fn with_manual_strength(self, strength: u8) -> SoundModes {
        let adaptive = self.bytes[STRENGTHS_AT] & ADAPTIVE_STRENGTH_BITS;
        let manual = (strength & ADAPTIVE_STRENGTH_BITS) << MANUAL_STRENGTH_SHIFT;
        self.with(STRENGTHS_AT, manual | adaptive)
    }

    #[must_use]
    pub(super) fn with_vocal(self, vocal: bool) -> SoundModes {
        let transparency = if vocal { VOCAL_MODE } else { FULLY_TRANSPARENT };
        self.with(TRANSPARENCY_AT, transparency)
    }

    #[must_use]
    pub(super) fn with_wind_reduction(self, reduced: bool) -> SoundModes {
        let others = self.bytes[WIND_AT] & !WIND_REDUCTION_BIT;
        self.with(WIND_AT, others | u8::from(reduced))
    }

    #[must_use]
    pub(super) fn cancels_noise(self) -> bool {
        self.ambient() == AMBIENT_ANC
    }

    fn with(mut self, at: usize, byte: u8) -> SoundModes {
        self.bytes[at] = byte;
        self
    }
}

#[cfg(test)]
mod tests;
