use std::fs;
use std::path::Path;

use serde_json::Value;

use super::picture;
use super::processes;
use crate::modules::theme::settings_file::FRAME_LIMIT;
use crate::modules::theme::settings_file::GRAPHICS_CHIP;
use crate::modules::theme::settings_file::GamePicture;
use crate::modules::theme::settings_file::LATEST_DLSS;
use crate::modules::theme::settings_file::OVERLAY;
use crate::modules::theme::settings_file::UPSCALE;
use crate::util::xdg;

const RECORDS: &str = "mars/games";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StartedWith {
    pub picture: GamePicture,
    pub live: bool,
}

impl StartedWith {
    #[must_use]
    pub(super) fn recorded(proc: &Path, app_id: &str) -> Option<StartedWith> {
        let file = xdg::runtime().join(RECORDS).join(format!("{app_id}.json"));
        let text = fs::read_to_string(file).ok()?;
        StartedWith::parsed(proc, &serde_json::from_str(&text).ok()?)
    }

    fn parsed(proc: &Path, record: &Value) -> Option<StartedWith> {
        let pid = u32::try_from(record.get("pid")?.as_u64()?).ok()?;
        let started = record.get("started")?.as_u64()?;
        if processes::stat_of(proc, pid)?.started != started {
            return None;
        }
        Some(StartedWith {
            picture: picture::from_json(record.get("picture")?),
            live: record.get("live") == Some(&Value::Bool(true)),
        })
    }

    #[must_use]
    pub(super) fn waits_for_a_restart(self, now: GamePicture) -> Vec<&'static str> {
        let was = self.picture;
        [
            (UPSCALE, was.upscale != now.upscale),
            (LATEST_DLSS, was.latest_dlss != now.latest_dlss),
            (GRAPHICS_CHIP, was.graphics_chip != now.graphics_chip),
            (
                FRAME_LIMIT,
                !self.live && was.frame_limit != now.frame_limit,
            ),
            (OVERLAY, !self.live && was.overlay != now.overlay),
        ]
        .into_iter()
        .filter_map(|(key, differs)| differs.then_some(key))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::theme::settings_file::GraphicsChip;
    use crate::modules::theme::settings_file::Overlay;
    use crate::modules::theme::settings_file::Upscale;

    const WITH_A_LIMIT: StartedWith = StartedWith {
        picture: GamePicture {
            upscale: Upscale::Off,
            latest_dlss: false,
            frame_limit: 60,
            overlay: Overlay::Off,
            graphics_chip: GraphicsChip::Dedicated,
        },
        live: true,
    };

    #[test]
    fn a_live_game_waits_only_for_what_it_reads_at_its_start() {
        let now = GamePicture {
            upscale: Upscale::Quality,
            frame_limit: 30,
            overlay: Overlay::AllStats,
            ..WITH_A_LIMIT.picture
        };
        assert_eq!(WITH_A_LIMIT.waits_for_a_restart(now), [UPSCALE]);
        let not_live = StartedWith {
            live: false,
            ..WITH_A_LIMIT
        };
        assert_eq!(
            not_live.waits_for_a_restart(now),
            [UPSCALE, FRAME_LIMIT, OVERLAY]
        );
        assert!(
            not_live
                .waits_for_a_restart(WITH_A_LIMIT.picture)
                .is_empty()
        );
    }
}
