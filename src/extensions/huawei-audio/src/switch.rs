use std::time::Duration;

use super::frame::Id;
use super::ids;
use super::request::Read;

const LOW_LATENCY_SETTLES_IN: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    AutoPause,
    LowLatency,
    SoundQuality,
}

impl Switch {
    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Switch::AutoPause => "auto_pause",
            Switch::LowLatency => "low_latency",
            Switch::SoundQuality => "sound_quality",
        }
    }

    #[must_use]
    pub(super) fn write_id(self) -> Id {
        match self {
            Switch::AutoPause => ids::AUTO_PAUSE_WRITE,
            Switch::LowLatency => ids::LOW_LATENCY,
            Switch::SoundQuality => ids::SOUND_QUALITY_WRITE,
        }
    }

    #[must_use]
    pub(super) fn read(self) -> Read {
        match self {
            Switch::AutoPause => Read::AutoPause,
            Switch::LowLatency => Read::LowLatency,
            Switch::SoundQuality => Read::SoundQuality,
        }
    }

    #[must_use]
    pub(super) fn settles_in(self) -> Duration {
        match self {
            Switch::LowLatency => LOW_LATENCY_SETTLES_IN,
            Switch::AutoPause | Switch::SoundQuality => Duration::ZERO,
        }
    }
}
