use mars_ext_accessory::Refused;
use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use serde_json::Value;

use super::Control;
use crate::colour::COLOURS;
use crate::settings::BRIGHTEST;
use crate::settings::PLAYER_BRIGHTNESSES;
use crate::settings::PLAYERS;
use crate::settings::STRONGEST;
use crate::settings::Settings;
use crate::settings::TURN_OFFS;

pub(super) fn changed(
    held: Settings,
    control: Control,
    value: &Value,
) -> Result<Settings, Refused> {
    let mut settings = held;
    match control {
        Control::Colour => settings.colour = one_of(control, COLOURS, value)?,
        Control::Brightness => settings.brightness = level(control, BRIGHTEST, value)?,
        Control::Player => settings.player = one_of(control, PLAYERS, value)?,
        Control::PlayerBrightness => {
            settings.player_brightness = one_of(control, PLAYER_BRIGHTNESSES, value)?;
        }
        Control::Vibration => settings.vibration = level(control, STRONGEST, value)?,
        Control::TurnOff => settings.turn_off = one_of(control, TURN_OFFS, value)?,
    }
    Ok(settings)
}

fn one_of<W: Copy + PartialEq>(
    control: Control,
    table: &[Choice<W>],
    value: &Value,
) -> Result<W, Refused> {
    let asked = value.as_str().and_then(|key| choices::by_key(table, key));
    let asked = asked.ok_or_else(|| {
        Refused::not_one_of(control.word(), table.iter().map(|choice| choice.key))
    })?;
    Ok(asked.wire)
}

fn level(control: Control, highest: u8, value: &Value) -> Result<u8, Refused> {
    let level = value.as_u64().and_then(|level| u8::try_from(level).ok());
    let level = level.filter(|level| *level <= highest);
    level.ok_or_else(|| Refused::BadValue {
        control: control.word(),
        takes: format!("a level from 0 to {highest}"),
    })
}
