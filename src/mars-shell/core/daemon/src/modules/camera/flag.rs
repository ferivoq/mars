use super::snapshot::CameraKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Flag {
    Mirror,
    Effects,
    Framing,
    LowLight,
}

impl Flag {
    pub(super) const ALL: [Flag; 4] = [Flag::Mirror, Flag::Effects, Flag::Framing, Flag::LowLight];
    pub(super) const THE_SERVICES: [Flag; 3] = [Flag::Mirror, Flag::Effects, Flag::Framing];

    #[must_use]
    pub(super) const fn key(self) -> &'static str {
        match self {
            Flag::Mirror => "mirror",
            Flag::Effects => "effects",
            Flag::Framing => "framing",
            Flag::LowLight => "low_light",
        }
    }

    #[must_use]
    pub(super) const fn cores_default(self) -> Option<bool> {
        match self {
            Flag::Mirror | Flag::LowLight => Some(false),
            Flag::Effects | Flag::Framing => None,
        }
    }

    #[must_use]
    pub(super) fn unchosen(self, kind: CameraKind) -> bool {
        match self {
            Flag::Mirror | Flag::LowLight => false,
            Flag::Effects => kind != CameraKind::Usb,
            Flag::Framing => kind == CameraKind::Builtin,
        }
    }
}
