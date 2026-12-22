use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use mars_ext_accessory::choices::by_wire;
use mars_ext_accessory::choices::table_view;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Control;
use super::Headphones;
use super::requests::VOLUME_STEPS_EACH_WAY;
use crate::choices;
use crate::heard::AMBIENT_LEVEL_AT_MOST;
use crate::noise::Noise;
use crate::readings::Named;

const SIX_VALUE_NAMES: [&str; 6] = [
    "Clear Bass",
    "400 Hz",
    "1 kHz",
    "2.5 kHz",
    "6.3 kHz",
    "16 kHz",
];
const TEN_VALUE_NAMES: [&str; 10] = [
    "31 Hz", "63 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];
const VOLUME_STEP_LAST: i8 = 2 * VOLUME_STEPS_EACH_WAY;

impl Headphones {
    #[must_use]
    pub(super) fn entry(&self) -> Value {
        let held = &self.readings;
        let tuning = held.speak_to_chat_tuning;
        let sensitivity = tuning.map(|(wire, _)| all_of(choices::SENSITIVITIES, wire));
        let timeout = tuning.map(|(_, wire)| all_of(choices::TIMEOUTS, wire));
        json!({
            "link": self.link.word(),
            "battery": held.battery.levels(),
            "charging": held.battery.charging(),
            "noise": held.noise.map(noise_view),
            "ambient_level": held.noise.map(|noise| json!({
                "value": noise.level(),
                "max": AMBIENT_LEVEL_AT_MOST,
            })),
            "eq": self.eq_view(),
            "eq_bands": self.eq_bands_view(),
            "auto_power_off": self.auto_power_off_view(),
            "speak_to_chat_sensitivity": sensitivity,
            "speak_to_chat_timeout": timeout,
            "voice_guidance_volume": held.voice_guidance_volume.map(volume_view),
            "switches": self.switches_view(),
            "about": self.about_view(),
            "ringing": false,
        })
    }

    fn eq_view(&self) -> Option<Value> {
        let offer = self.readings.eq_offer.as_ref()?;
        let preset = self.readings.eq.map(|held| held.preset);
        let offered = |choice: &Choice<u8>| offer.presets.contains(&choice.wire);
        let view = table_view(choices::EQ_PRESETS, offered, preset, choices::CUSTOM);
        Some(view)
    }

    fn eq_bands_view(&self) -> Option<Vec<Value>> {
        let last = self.eq_step_last()?;
        let held = self.readings.eq?;
        let steps = held.values.steps();
        let names: &[&str] = if steps.len() == SIX_VALUE_NAMES.len() {
            &SIX_VALUE_NAMES
        } else {
            &TEN_VALUE_NAMES
        };
        let bands = steps.iter().zip(names).enumerate();
        let rows = bands.map(|(band, (step, name))| {
            json!({
                "control": Control::EqBand(band).word(),
                "name": name,
                "value": (*step <= last).then_some(*step),
                "max": last,
            })
        });
        Some(rows.collect())
    }

    fn auto_power_off_view(&self) -> Option<Value> {
        let held = self.readings.auto_power_off?;
        let codes = self.auto_power_off_codes();
        let offered = |choice: &Choice<u8>| codes.contains(&choice.wire);
        let view = table_view(choices::AUTO_POWER_OFF, offered, Some(held), Held::Unnamed);
        Some(view)
    }

    fn switches_view(&self) -> Value {
        let held = &self.readings;
        let named = Named::SWITCHES.map(|named| (named.word(), held.switch(named)));
        let plain = [
            ("focus_on_voice", held.noise.map(Noise::voice)),
            ("upscaling", held.upscaling),
            ("speak_to_chat", held.speak_to_chat),
            ("pause_when_taken_off", held.pause_when_taken_off),
            ("voice_guidance", held.voice_guidance),
        ];
        let reported: Map<String, Value> = plain
            .into_iter()
            .chain(named)
            .filter_map(|(word, on)| Some((word.to_string(), Value::Bool(on?))))
            .collect();
        Value::Object(reported)
    }

    fn about_view(&self) -> Vec<Value> {
        let held = &self.readings;
        let codec = held.codec.and_then(|wire| by_wire(choices::CODECS, wire));
        let multipoint = held.switch(Named::Multipoint);
        let lines = [
            ("model", "Model", held.model_name.clone()),
            ("firmware", "Software version", held.firmware.clone()),
            (
                "codec",
                "Audio codec",
                codec.map(|codec| codec.name.to_string()),
            ),
            (
                "multipoint",
                "Connect to 2 devices at once",
                multipoint.map(|on| String::from(if on { "On" } else { "Off" })),
            ),
        ];
        let known = lines.into_iter().filter_map(|(key, name, value)| {
            let value = value?;
            Some(json!({"key": key, "name": name, "value": value}))
        });
        known.collect()
    }
}

fn noise_view(noise: Noise) -> Value {
    let modes = noise.modes().iter();
    let held = noise.mode().map_or(Held::Unreported, |mode| Held::Named {
        key: mode.key(),
        name: mode.name(),
    });
    mars_ext_accessory::choices::view(modes.map(|mode| (mode.key(), mode.name())), held)
}

fn all_of(table: &[Choice<u8>], held: u8) -> Value {
    table_view(table, |_| true, Some(held), Held::Unnamed)
}

fn volume_view(volume: i8) -> Value {
    let step = volume.checked_add(VOLUME_STEPS_EACH_WAY);
    let within = step.filter(|step| (0..=VOLUME_STEP_LAST).contains(step));
    json!({"value": within, "max": VOLUME_STEP_LAST})
}
