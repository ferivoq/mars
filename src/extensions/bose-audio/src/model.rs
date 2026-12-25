use super::request::Question;

const SPEAKER_PRODUCTS: &str = "bose-soundlink";
const SPEAKER_NOUN: &str = "speaker";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Headphones,
    Earbuds,
}

impl Kind {
    #[must_use]
    pub(super) fn noun(self) -> &'static str {
        match self {
            Kind::Headphones => "headphones",
            Kind::Earbuds => "earbuds",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access {
    No,
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Features {
    pub kind: Kind,
    pub notifications: bool,
    pub modes: Access,
    pub cnc: Access,
    pub anr: Access,
    pub eq: Access,
    pub multipoint: Access,
    pub self_voice: Access,
    pub auto_off: Access,
    pub shortcut: Access,
    pub prompts: Access,
}

impl Features {
    const fn only_common(kind: Kind) -> Features {
        Features {
            kind,
            notifications: false,
            modes: Access::No,
            cnc: Access::No,
            anr: Access::No,
            eq: Access::No,
            multipoint: Access::No,
            self_voice: Access::No,
            auto_off: Access::No,
            shortcut: Access::No,
            prompts: Access::No,
        }
    }

    const fn read_only(kind: Kind) -> Features {
        Features {
            modes: Access::Read,
            cnc: Access::Read,
            eq: Access::Read,
            multipoint: Access::Read,
            self_voice: Access::Read,
            ..Features::only_common(kind)
        }
    }

    #[must_use]
    pub(super) fn questions(&self) -> Vec<Question> {
        let asked_when = [
            (Question::Notifications, self.notifications),
            (Question::Battery, true),
            (Question::Firmware, true),
            (Question::Mode, self.modes != Access::No),
            (Question::Modes, self.modes == Access::Write),
            (Question::Cnc, self.cnc != Access::No),
            (Question::Anr, self.anr != Access::No),
            (Question::Eq, self.eq != Access::No),
            (Question::Multipoint, self.multipoint != Access::No),
            (Question::SelfVoice, self.self_voice != Access::No),
            (Question::AutoOff, self.auto_off != Access::No),
            (Question::Shortcut, self.shortcut != Access::No),
            (Question::Prompts, self.prompts != Access::No),
        ];
        let asked = asked_when.into_iter().filter(|(_, asked)| *asked);
        asked.map(|(question, _)| question).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Model {
    Qc35,
    Nc700,
    Qc45,
    QcHeadphones,
    Ultra2Headphones,
    Ultra2Earbuds,
    QcEarbuds,
    UltraOpen,
    Unreported(Kind),
    Unknown,
    Speaker,
}

impl Model {
    #[must_use]
    pub(super) fn of_product_id(id: u16) -> Option<Model> {
        Some(match id {
            0x400c | 0x4020 => Model::Qc35,
            0x4024 => Model::Nc700,
            0x4039 => Model::Qc45,
            0x4075 => Model::QcHeadphones,
            0x4082 => Model::Ultra2Headphones,
            0x4062 => Model::Ultra2Earbuds,
            0x402f => Model::QcEarbuds,
            0x4068 => Model::UltraOpen,
            0x4066 | 0x4083 => Model::Unreported(Kind::Headphones),
            0x4064 | 0x4072 | 0x402d | 0x403a | 0x4018 => Model::Unreported(Kind::Earbuds),
            _ => return None,
        })
    }

    #[must_use]
    pub(super) fn of_product(product: &str) -> Model {
        match product {
            "bose-quietcomfort-35" | "bose-quietcomfort-35-ii" => Model::Qc35,
            "bose-noise-cancelling-headphones-700" => Model::Nc700,
            "bose-quietcomfort-45" => Model::Qc45,
            "bose-quietcomfort-headphones" => Model::QcHeadphones,
            "bose-quietcomfort-ultra-headphones-2nd-gen" => Model::Ultra2Headphones,
            "bose-quietcomfort-ultra-earbuds-2nd-gen" => Model::Ultra2Earbuds,
            "bose-quietcomfort-earbuds-2020" => Model::QcEarbuds,
            "bose-ultra-open-earbuds" => Model::UltraOpen,
            "bose-quietcomfort-ultra-headphones" | "bose-quietcomfort-headphones-2nd-gen" => {
                Model::Unreported(Kind::Headphones)
            }
            "bose-quietcomfort-ultra-earbuds"
            | "bose-quietcomfort-earbuds-ii"
            | "bose-quietcomfort-earbuds-2024"
            | "bose-sport-earbuds"
            | "bose-soundsport-free"
            | "bose-sport-open-earbuds" => Model::Unreported(Kind::Earbuds),
            speaker if speaker.starts_with(SPEAKER_PRODUCTS) => Model::Speaker,
            _ => Model::Unknown,
        }
    }

    #[must_use]
    pub(super) fn noun(self) -> &'static str {
        self.features().map_or(SPEAKER_NOUN, |has| has.kind.noun())
    }

    #[must_use]
    pub(super) fn features(self) -> Option<Features> {
        Some(match self {
            Model::Qc35 => QC35,
            Model::Nc700 => NC700,
            Model::Qc45 => QC45,
            Model::QcHeadphones => QC_HEADPHONES,
            Model::Ultra2Headphones => ULTRA2_HEADPHONES,
            Model::Ultra2Earbuds => ULTRA2_EARBUDS,
            Model::QcEarbuds => QC_EARBUDS,
            Model::UltraOpen => ULTRA_OPEN,
            Model::Unreported(kind) => Features::read_only(kind),
            Model::Unknown => Features::only_common(Kind::Headphones),
            Model::Speaker => return None,
        })
    }
}

const QC35: Features = Features {
    anr: Access::Write,
    self_voice: Access::Write,
    auto_off: Access::Write,
    shortcut: Access::Write,
    prompts: Access::Write,
    ..Features::only_common(Kind::Headphones)
};

const NC700: Features = Features {
    notifications: true,
    cnc: Access::Write,
    eq: Access::Write,
    multipoint: Access::Read,
    self_voice: Access::Write,
    auto_off: Access::Read,
    shortcut: Access::Write,
    ..Features::only_common(Kind::Headphones)
};

const QC45: Features = Features {
    modes: Access::Write,
    cnc: Access::Read,
    eq: Access::Read,
    multipoint: Access::Read,
    self_voice: Access::Write,
    ..Features::only_common(Kind::Headphones)
};

const QC_HEADPHONES: Features = Features {
    modes: Access::Write,
    cnc: Access::Read,
    eq: Access::Write,
    self_voice: Access::Write,
    ..Features::only_common(Kind::Headphones)
};

const ULTRA2_HEADPHONES: Features = Features {
    modes: Access::Write,
    cnc: Access::Read,
    eq: Access::Write,
    multipoint: Access::Write,
    self_voice: Access::Write,
    ..Features::only_common(Kind::Headphones)
};

const ULTRA2_EARBUDS: Features = Features {
    modes: Access::Write,
    cnc: Access::No,
    ..Features::read_only(Kind::Earbuds)
};

const QC_EARBUDS: Features = Features {
    modes: Access::Write,
    ..Features::read_only(Kind::Earbuds)
};

const ULTRA_OPEN: Features = Features {
    modes: Access::Write,
    cnc: Access::No,
    self_voice: Access::No,
    ..Features::read_only(Kind::Earbuds)
};

#[cfg(test)]
mod tests;
