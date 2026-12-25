use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::Entry;
use crate::modules::theme::settings_file::FRAME_LIMIT;
use crate::modules::theme::settings_file::GRAPHICS_CHIP;
use crate::modules::theme::settings_file::GamePicture;
use crate::modules::theme::settings_file::GraphicsChip;
use crate::modules::theme::settings_file::LATEST_DLSS;
use crate::modules::theme::settings_file::OVERLAY;
use crate::modules::theme::settings_file::Overlay;
use crate::modules::theme::settings_file::OwnPicture;
use crate::modules::theme::settings_file::RENDER_SCALE;
use crate::modules::theme::settings_file::UPSCALE;
use crate::modules::theme::settings_file::Upscale;

pub(super) const KEYS: [&str; 5] = [UPSCALE, LATEST_DLSS, FRAME_LIMIT, OVERLAY, GRAPHICS_CHIP];
const HIGHEST_LIMIT: i64 = 1000;

fn own_in(values: &Value) -> OwnPicture {
    let name = |key: &str| values.get(key).and_then(Value::as_str);
    OwnPicture {
        upscale: name(UPSCALE).and_then(Upscale::from_name),
        latest_dlss: values.get(LATEST_DLSS).and_then(Value::as_bool),
        frame_limit: values
            .get(FRAME_LIMIT)
            .and_then(Value::as_u64)
            .and_then(|limit| u32::try_from(limit).ok()),
        overlay: name(OVERLAY).and_then(Overlay::from_name),
        graphics_chip: name(GRAPHICS_CHIP).and_then(GraphicsChip::from_name),
    }
}

#[must_use]
pub(super) fn from_json(values: &Value) -> GamePicture {
    own_in(values).over(GamePicture::default())
}

#[must_use]
pub(super) fn json_of(picture: GamePicture) -> Value {
    json!({
        UPSCALE: picture.upscale.as_str(),
        LATEST_DLSS: picture.latest_dlss,
        FRAME_LIMIT: picture.frame_limit,
        OVERLAY: picture.overlay.as_str(),
        GRAPHICS_CHIP: picture.graphics_chip.as_str(),
    })
}

#[must_use]
pub(super) fn json_of_own(own: OwnPicture) -> Value {
    let changed = [
        (UPSCALE, own.upscale.map(|level| json!(level.as_str()))),
        (LATEST_DLSS, own.latest_dlss.map(Value::from)),
        (FRAME_LIMIT, own.frame_limit.map(Value::from)),
        (OVERLAY, own.overlay.map(|kind| json!(kind.as_str()))),
        (
            GRAPHICS_CHIP,
            own.graphics_chip.map(|chip| json!(chip.as_str())),
        ),
    ];
    let changed: Map<String, Value> = changed
        .into_iter()
        .filter_map(|(key, value)| Some((key.to_string(), value?)))
        .collect();
    Value::Object(changed)
}

pub(super) fn entries(args: &Value) -> Result<Vec<(&'static str, Entry)>, CmdError> {
    let mut entries = Vec::new();
    for key in KEYS {
        let Some(asked) = args.get(key) else {
            continue;
        };
        let entry = entry_of(key, asked).ok_or_else(|| {
            CmdError::bad_request(format!("{key}: {asked} isn't one of its values"))
        })?;
        entries.push((key, entry));
        if key == UPSCALE {
            entries.push((RENDER_SCALE, Entry::Absent));
        }
    }
    Ok(entries)
}

fn entry_of(key: &str, asked: &Value) -> Option<Entry> {
    let text = |name: &str| Entry::Text(name.to_string());
    match key {
        UPSCALE => Upscale::from_name(asked.as_str()?).map(|level| text(level.as_str())),
        OVERLAY => Overlay::from_name(asked.as_str()?).map(|kind| text(kind.as_str())),
        GRAPHICS_CHIP => GraphicsChip::from_name(asked.as_str()?).map(|chip| text(chip.as_str())),
        LATEST_DLSS => asked.as_bool().map(Entry::Flag),
        _ => asked
            .as_i64()
            .filter(|limit| (0..=HIGHEST_LIMIT).contains(limit))
            .map(Entry::Integer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_survives_the_way_there_and_back() {
        let picture = GamePicture {
            upscale: Upscale::Performance,
            latest_dlss: true,
            frame_limit: 72,
            overlay: Overlay::FrameRate,
            graphics_chip: GraphicsChip::BuiltIn,
        };
        assert_eq!(from_json(&json_of(picture)), picture);
        assert_eq!(from_json(&json!({"upscale": 3})), GamePicture::default());
    }

    #[test]
    fn only_what_a_game_changed_is_told() {
        let own = OwnPicture {
            overlay: Some(Overlay::Off),
            ..OwnPicture::default()
        };
        assert_eq!(json_of_own(own), json!({"overlay": "off"}));
    }

    #[test]
    fn choosing_a_level_takes_the_old_render_scale_away() {
        assert_eq!(
            entries(&json!({"upscale": "quality", "frame_limit": 60})).unwrap(),
            [
                (UPSCALE, Entry::Text("quality".into())),
                (RENDER_SCALE, Entry::Absent),
                (FRAME_LIMIT, Entry::Integer(60)),
            ]
        );
    }

    #[test]
    fn a_value_that_is_no_choice_is_refused() {
        for wrong in [
            json!({"upscale": true}),
            json!({"frame_limit": -1}),
            json!({"frame_limit": 60.5}),
            json!({"overlay": "all"}),
            json!({"graphics_chip": null}),
        ] {
            assert_eq!(entries(&wrong).unwrap_err().code, "bad_request", "{wrong}");
        }
    }
}
