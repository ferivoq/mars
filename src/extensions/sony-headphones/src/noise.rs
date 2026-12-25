const NC_ON_OFF: u8 = 0x00;
const NC_DUAL_SINGLE_OFF: u8 = 0x02;
const NC_OFF: u8 = 0x00;
const NC_ON: u8 = 0x01;
const NC_SINGLE: u8 = 0x01;
const NC_DUAL: u8 = 0x02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoiseMode {
    Off,
    Anc,
    Wind,
    Ambient,
}

impl NoiseMode {
    const ALL: [NoiseMode; 4] = [
        NoiseMode::Off,
        NoiseMode::Anc,
        NoiseMode::Wind,
        NoiseMode::Ambient,
    ];

    #[must_use]
    pub(super) fn from_key(key: &str) -> Option<NoiseMode> {
        NoiseMode::ALL.into_iter().find(|mode| mode.key() == key)
    }

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            NoiseMode::Off => "off",
            NoiseMode::Anc => "anc",
            NoiseMode::Wind => "wind",
            NoiseMode::Ambient => "ambient",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            NoiseMode::Off => "Off",
            NoiseMode::Anc => "Noise canceling",
            NoiseMode::Wind => "Wind noise reduction",
            NoiseMode::Ambient => "Ambient sound",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NcKind {
    OnOff,
    DualSingle,
}

impl NcKind {
    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            NcKind::OnOff => NC_ON_OFF,
            NcKind::DualSingle => NC_DUAL_SINGLE_OFF,
        }
    }

    #[must_use]
    pub(super) fn from_wire(wire: u8) -> Option<NcKind> {
        match wire {
            NC_ON_OFF => Some(NcKind::OnOff),
            NC_DUAL_SINGLE_OFF => Some(NcKind::DualSingle),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Noise {
    V1 {
        on: bool,
        kind: NcKind,
        value: u8,
        voice: bool,
        level: u8,
    },
    V2 {
        on: bool,
        ambient: bool,
        voice: bool,
        level: u8,
    },
}

impl Noise {
    #[must_use]
    pub(super) fn mode(self) -> Option<NoiseMode> {
        match self {
            Noise::V1 { on: false, .. } | Noise::V2 { on: false, .. } => Some(NoiseMode::Off),
            Noise::V2 { ambient: true, .. } => Some(NoiseMode::Ambient),
            Noise::V2 { ambient: false, .. } => Some(NoiseMode::Anc),
            Noise::V1 { kind, value, .. } => match (kind, value) {
                (_, NC_OFF) => Some(NoiseMode::Ambient),
                (NcKind::OnOff, NC_ON) | (NcKind::DualSingle, NC_DUAL) => Some(NoiseMode::Anc),
                (NcKind::DualSingle, NC_SINGLE) => Some(NoiseMode::Wind),
                _ => None,
            },
        }
    }

    #[must_use]
    pub(super) fn modes(self) -> &'static [NoiseMode] {
        match self {
            Noise::V1 {
                kind: NcKind::DualSingle,
                ..
            } => &NoiseMode::ALL,
            Noise::V1 {
                kind: NcKind::OnOff,
                ..
            }
            | Noise::V2 { .. } => &[NoiseMode::Off, NoiseMode::Anc, NoiseMode::Ambient],
        }
    }

    #[must_use]
    pub(super) fn voice(self) -> bool {
        match self {
            Noise::V1 { voice, .. } | Noise::V2 { voice, .. } => voice,
        }
    }

    #[must_use]
    pub(super) fn level(self) -> u8 {
        match self {
            Noise::V1 { level, .. } | Noise::V2 { level, .. } => level,
        }
    }

    #[must_use]
    pub(super) fn with_mode(self, mode: NoiseMode) -> Option<Noise> {
        if !self.modes().contains(&mode) {
            return None;
        }
        Some(match (self, mode) {
            (
                Noise::V1 {
                    kind, voice, level, ..
                },
                mode,
            ) => {
                let value = match (kind, mode) {
                    (_, NoiseMode::Off | NoiseMode::Ambient) => NC_OFF,
                    (NcKind::OnOff, _) => NC_ON,
                    (NcKind::DualSingle, NoiseMode::Wind) => NC_SINGLE,
                    (NcKind::DualSingle, NoiseMode::Anc) => NC_DUAL,
                };
                let on = mode != NoiseMode::Off;
                Noise::V1 {
                    on,
                    kind,
                    value,
                    voice,
                    level,
                }
            }
            (
                Noise::V2 {
                    ambient,
                    voice,
                    level,
                    ..
                },
                NoiseMode::Off,
            ) => Noise::V2 {
                on: false,
                ambient,
                voice,
                level,
            },
            (Noise::V2 { voice, level, .. }, mode) => {
                let ambient = mode == NoiseMode::Ambient;
                Noise::V2 {
                    on: true,
                    ambient,
                    voice,
                    level,
                }
            }
        })
    }

    #[must_use]
    pub(super) fn with_voice(self, focus: bool) -> Noise {
        match self {
            Noise::V1 {
                on,
                kind,
                value,
                level,
                ..
            } => Noise::V1 {
                on,
                kind,
                value,
                voice: focus,
                level,
            },
            Noise::V2 {
                on, ambient, level, ..
            } => Noise::V2 {
                on,
                ambient,
                voice: focus,
                level,
            },
        }
    }

    #[must_use]
    pub(super) fn with_level(self, heard: u8) -> Noise {
        match self {
            Noise::V1 {
                on,
                kind,
                value,
                voice,
                ..
            } => Noise::V1 {
                on,
                kind,
                value,
                voice,
                level: heard,
            },
            Noise::V2 {
                on, ambient, voice, ..
            } => Noise::V2 {
                on,
                ambient,
                voice,
                level: heard,
            },
        }
    }
}
