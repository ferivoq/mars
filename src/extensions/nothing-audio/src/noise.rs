const OFF: u8 = 0x05;
const TRANSPARENCY: u8 = 0x07;
const OFF_ONLY_REPORTED: u8 = 0x00;
const TRANSPARENCY_ONLY_REPORTED: u8 = 0xfe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strength {
    High,
    Mid,
    Low,
    Adaptive,
}

impl Strength {
    pub(super) const ALL: [Strength; 4] = [
        Strength::High,
        Strength::Mid,
        Strength::Low,
        Strength::Adaptive,
    ];

    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            Strength::High => 0x01,
            Strength::Mid => 0x02,
            Strength::Low => 0x03,
            Strength::Adaptive => 0x04,
        }
    }

    #[must_use]
    pub(super) fn of_wire(byte: u8) -> Option<Strength> {
        Strength::ALL
            .into_iter()
            .find(|strength| strength.wire() == byte)
    }

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            Strength::High => "high",
            Strength::Mid => "mid",
            Strength::Low => "low",
            Strength::Adaptive => "adaptive",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Strength::High => "High",
            Strength::Mid => "Mid",
            Strength::Low => "Low",
            Strength::Adaptive => "Adaptive",
        }
    }

    #[must_use]
    pub(super) fn of_key(key: &str) -> Option<Strength> {
        Strength::ALL
            .into_iter()
            .find(|strength| strength.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoiseMode {
    Cancelling(Strength),
    Transparency,
    Off,
}

impl NoiseMode {
    #[must_use]
    pub(super) fn wire(self) -> u8 {
        match self {
            NoiseMode::Cancelling(strength) => strength.wire(),
            NoiseMode::Transparency => TRANSPARENCY,
            NoiseMode::Off => OFF,
        }
    }

    #[must_use]
    pub(super) fn of_wire(byte: u8) -> Option<NoiseMode> {
        match byte {
            OFF => Some(NoiseMode::Off),
            TRANSPARENCY => Some(NoiseMode::Transparency),
            other => Strength::of_wire(other).map(NoiseMode::Cancelling),
        }
    }

    #[must_use]
    pub(super) fn of_report(byte: u8) -> Option<NoiseMode> {
        match byte {
            OFF_ONLY_REPORTED => Some(NoiseMode::Off),
            TRANSPARENCY_ONLY_REPORTED => Some(NoiseMode::Transparency),
            sendable => NoiseMode::of_wire(sendable),
        }
    }

    #[must_use]
    pub(super) fn kind(self) -> Kind {
        match self {
            NoiseMode::Cancelling(_) => Kind::Cancelling,
            NoiseMode::Transparency => Kind::Transparency,
            NoiseMode::Off => Kind::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Cancelling,
    Transparency,
    Off,
}

impl Kind {
    pub(super) const ALL: [Kind; 3] = [Kind::Cancelling, Kind::Transparency, Kind::Off];

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            Kind::Cancelling => "anc",
            Kind::Transparency => "ambient",
            Kind::Off => "off",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Cancelling => "Noise cancellation",
            Kind::Transparency => "Transparency",
            Kind::Off => "Off",
        }
    }

    #[must_use]
    pub(super) fn of_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.key() == key)
    }
}
