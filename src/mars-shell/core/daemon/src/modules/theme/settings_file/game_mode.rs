use std::collections::BTreeMap;

use toml_edit::Item;
use toml_edit::Table;

use super::keys::FRAME_LIMIT;
use super::keys::GAMES;
use super::keys::GRAPHICS_CHIP;
use super::keys::HOLD_NOTIFICATIONS;
use super::keys::KEEP_AWAKE;
use super::keys::LATEST_DLSS;
use super::keys::MUTE_CLICKS;
use super::keys::OVERLAY;
use super::keys::PERFORMANCE_ON_BATTERY;
use super::keys::RENDER_SCALE;
use super::keys::UPSCALE;
use super::table_values::flag_in;
use super::table_values::integer_in;
use super::table_values::number_in;
use super::table_values::text_in;

const QUALITY_SCALE_FROM: f64 = 0.72;
const BALANCED_SCALE_FROM: f64 = 0.58;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Upscale {
    #[default]
    Off,
    Quality,
    Balanced,
    Performance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    Off,
    FrameRate,
    AllStats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphicsChip {
    #[default]
    Dedicated,
    BuiltIn,
}

impl Upscale {
    pub const ALL: [Upscale; 4] = [
        Upscale::Off,
        Upscale::Quality,
        Upscale::Balanced,
        Upscale::Performance,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Upscale::Off => "off",
            Upscale::Quality => "quality",
            Upscale::Balanced => "balanced",
            Upscale::Performance => "performance",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Upscale> {
        Upscale::ALL
            .into_iter()
            .find(|level| level.as_str() == name)
    }

    fn of_render_scale(scale: Option<f64>) -> Upscale {
        match scale {
            Some(scale) if scale >= QUALITY_SCALE_FROM => Upscale::Quality,
            Some(scale) if scale < BALANCED_SCALE_FROM => Upscale::Performance,
            _ => Upscale::Balanced,
        }
    }
}

impl Overlay {
    pub const ALL: [Overlay; 3] = [Overlay::Off, Overlay::FrameRate, Overlay::AllStats];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Overlay::Off => "off",
            Overlay::FrameRate => "frame_rate",
            Overlay::AllStats => "all_stats",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Overlay> {
        Overlay::ALL.into_iter().find(|kind| kind.as_str() == name)
    }
}

impl GraphicsChip {
    pub const ALL: [GraphicsChip; 2] = [GraphicsChip::Dedicated, GraphicsChip::BuiltIn];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            GraphicsChip::Dedicated => "dedicated",
            GraphicsChip::BuiltIn => "built_in",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<GraphicsChip> {
        GraphicsChip::ALL
            .into_iter()
            .find(|chip| chip.as_str() == name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamePicture {
    pub upscale: Upscale,
    pub latest_dlss: bool,
    pub frame_limit: u32,
    pub overlay: Overlay,
    pub graphics_chip: GraphicsChip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnPicture {
    pub upscale: Option<Upscale>,
    pub latest_dlss: Option<bool>,
    pub frame_limit: Option<u32>,
    pub overlay: Option<Overlay>,
    pub graphics_chip: Option<GraphicsChip>,
}

impl OwnPicture {
    #[must_use]
    pub fn over(self, every: GamePicture) -> GamePicture {
        GamePicture {
            upscale: self.upscale.unwrap_or(every.upscale),
            latest_dlss: self.latest_dlss.unwrap_or(every.latest_dlss),
            frame_limit: self.frame_limit.unwrap_or(every.frame_limit),
            overlay: self.overlay.unwrap_or(every.overlay),
            graphics_chip: self.graphics_chip.unwrap_or(every.graphics_chip),
        }
    }

    #[must_use]
    pub fn is_empty(self) -> bool {
        self == OwnPicture::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a switch of its own on the Settings page"
)]
pub struct GameModeSetting {
    pub hold_notifications: bool,
    pub mute_clicks: bool,
    pub keep_awake: bool,
    pub performance_on_battery: bool,
    pub every_game: GamePicture,
    pub own_by_app: BTreeMap<String, OwnPicture>,
}

impl Default for GameModeSetting {
    fn default() -> GameModeSetting {
        GameModeSetting {
            hold_notifications: true,
            mute_clicks: true,
            keep_awake: true,
            performance_on_battery: false,
            every_game: GamePicture::default(),
            own_by_app: BTreeMap::new(),
        }
    }
}

impl GameModeSetting {
    #[must_use]
    pub fn picture_of(&self, app_id: &str) -> GamePicture {
        self.own_by_app
            .get(app_id)
            .copied()
            .unwrap_or_default()
            .over(self.every_game)
    }
}

pub(super) fn game_mode_in(table: Option<&Table>) -> GameModeSetting {
    let defaults = GameModeSetting::default();
    let flag = |key: &str, default: bool| flag_in(table, key).unwrap_or(default);
    GameModeSetting {
        hold_notifications: flag(HOLD_NOTIFICATIONS, defaults.hold_notifications),
        mute_clicks: flag(MUTE_CLICKS, defaults.mute_clicks),
        keep_awake: flag(KEEP_AWAKE, defaults.keep_awake),
        performance_on_battery: flag(PERFORMANCE_ON_BATTERY, defaults.performance_on_battery),
        every_game: picture_in(table).over(defaults.every_game),
        own_by_app: own_by_app_in(table),
    }
}

fn own_by_app_in(table: Option<&Table>) -> BTreeMap<String, OwnPicture> {
    let Some(games) = table
        .and_then(|table| table.get(GAMES))
        .and_then(Item::as_table)
    else {
        return BTreeMap::new();
    };
    games
        .iter()
        .map(|(app_id, game)| (app_id.to_string(), picture_in(game.as_table())))
        .filter(|(_, own)| !own.is_empty())
        .collect()
}

fn picture_in(table: Option<&Table>) -> OwnPicture {
    OwnPicture {
        upscale: upscale_in(table),
        latest_dlss: flag_in(table, LATEST_DLSS),
        frame_limit: integer_in(table, FRAME_LIMIT).and_then(|limit| u32::try_from(limit).ok()),
        overlay: overlay_in(table),
        graphics_chip: text_in(table, GRAPHICS_CHIP)
            .and_then(|name| GraphicsChip::from_name(&name)),
    }
}

fn upscale_in(table: Option<&Table>) -> Option<Upscale> {
    match flag_in(table, UPSCALE) {
        Some(true) => Some(Upscale::of_render_scale(number_in(table, RENDER_SCALE))),
        Some(false) => Some(Upscale::Off),
        None => Upscale::from_name(&text_in(table, UPSCALE)?),
    }
}

fn overlay_in(table: Option<&Table>) -> Option<Overlay> {
    match flag_in(table, OVERLAY) {
        Some(true) => Some(Overlay::AllStats),
        Some(false) => Some(Overlay::Off),
        None => Overlay::from_name(&text_in(table, OVERLAY)?),
    }
}

#[cfg(test)]
mod tests {
    use toml_edit::DocumentMut;

    use super::super::keys::GAME_MODE;
    use super::*;

    fn read(text: &str) -> GameModeSetting {
        let document: DocumentMut = text.parse().unwrap();
        game_mode_in(document.get(GAME_MODE).and_then(Item::as_table))
    }

    #[test]
    fn a_game_keeps_what_it_changed_and_follows_every_game_for_the_rest() {
        let read = read(
            "[game_mode]\nupscale = \"balanced\"\nframe_limit = 60\n\n\
             [game_mode.games.70]\nupscale = \"off\"\noverlay = \"frame_rate\"\n",
        );
        assert_eq!(
            read.picture_of("70"),
            GamePicture {
                upscale: Upscale::Off,
                frame_limit: 60,
                overlay: Overlay::FrameRate,
                ..GamePicture::default()
            }
        );
        assert_eq!(read.picture_of("80"), read.every_game);
        assert_eq!(read.every_game.upscale, Upscale::Balanced);
    }

    #[test]
    fn switches_and_a_render_scale_from_before_the_levels_still_count() {
        for (scale, level) in [
            ("0.77", Upscale::Quality),
            ("0.67", Upscale::Balanced),
            ("0.5", Upscale::Performance),
        ] {
            let read = read(&format!(
                "[game_mode]\nupscale = true\nrender_scale = {scale}\noverlay = true\n"
            ));
            assert_eq!(read.every_game.upscale, level, "{scale}");
            assert_eq!(read.every_game.overlay, Overlay::AllStats);
        }
        let off = read("[game_mode]\nupscale = false\nrender_scale = 0.5\noverlay = false\n");
        assert_eq!(off.every_game, GamePicture::default());
    }

    #[test]
    fn what_cannot_be_read_counts_as_not_there() {
        let read = read(
            "[game_mode]\nupscale = \"most\"\nframe_limit = -5\ngraphics_chip = 3\n\n\
             [game_mode.games]\n70 = 4\n\n[game_mode.games.80]\n",
        );
        assert_eq!(read, GameModeSetting::default());
    }
}
