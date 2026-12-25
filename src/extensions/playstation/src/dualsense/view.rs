use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Value;
use serde_json::json;

use super::DualSense;
use crate::colour::COLOURS;
use crate::colour::Colour;
use crate::look::Bus;
use crate::settings::BRIGHTEST;
use crate::settings::PLAYER_BRIGHTNESSES;
use crate::settings::PLAYERS;
use crate::settings::STRONGEST;
use crate::settings::TURN_OFFS;
use crate::users::User;

impl DualSense {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let present = self.present.as_ref();
        json!({
            "link": self.link.word(),
            "noun": "controller",
            "used_by": present.and_then(|present| present.user).map(User::name),
            "wired": present.is_some_and(|present| present.bus == Bus::Usb),
            "colour": self.colours(),
            "brightness": {"value": self.settings.brightness, "max": BRIGHTEST},
            "player": picked(PLAYERS, self.settings.player),
            "player_brightness": picked(PLAYER_BRIGHTNESSES, self.settings.player_brightness),
            "vibration": {"value": self.settings.vibration, "max": STRONGEST},
            "turn_off": picked(TURN_OFFS, self.settings.turn_off),
        })
    }

    fn colours(&self) -> Value {
        let options = COLOURS.iter().map(|choice| {
            let rgb = choice.wire.rgb(self.theme.filter(|_| choice.wire == Colour::Theme));
            json!({"key": choice.key, "name": choice.name, "rgb": rgb.hex(), "cycles": choice.wire == Colour::Rainbow})
        });
        let options: Vec<Value> = options.collect();
        let chosen = choices::by_wire(COLOURS, self.settings.colour).map(|choice| choice.key);
        json!({"chosen": chosen, "options": options})
    }
}

fn picked<W: Copy + PartialEq>(table: &[Choice<W>], held: W) -> Value {
    choices::table_view(table, |_| true, Some(held), Held::Unnamed)
}
