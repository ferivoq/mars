use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Held;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use super::Control;
use super::Earphones;
use crate::message::BassStep;
use crate::model::RingForm;
use crate::noise::Kind;

const FIRMWARE_KEY: &str = "firmware";
const FIRMWARE_NAME: &str = "Software version";

impl Earphones {
    pub(super) fn entry(&self) -> Value {
        let battery = self.reported.battery;
        let ringing = self.reported.ringing;
        json!({
            "link": self.link.word(),
            "battery": battery.levels(),
            "charging": battery.charging(),
            "noise": self.noise_entry(),
            "anc_strength": self.strength_entry(),
            "eq": self.equalizer_entry(),
            "bass_level": self.bass_level_entry(),
            "switches": self.switches_entry(),
            "about": self.about_entry(),
            "find": self.find_entry(),
            "ringing": ringing.whole,
        })
    }

    fn noise_entry(&self) -> Value {
        let Some(mode) = self.reported.noise else {
            return Value::Null;
        };
        let kind = mode.kind();
        let held = Held::Named {
            key: kind.key(),
            name: kind.name(),
        };
        let offered = Kind::ALL.into_iter();
        let offered = offered.map(|kind| (kind.key(), kind.name()));
        choices::view(offered, held)
    }

    fn strength_entry(&self) -> Value {
        let offered = self.has().noise.unwrap_or_default();
        if offered.is_empty() || self.reported.noise.is_none() {
            return Value::Null;
        }
        let held = self.reported.last_strength;
        let held = held.map_or(Held::Unreported, |strength| Held::Named {
            key: strength.key(),
            name: strength.name(),
        });
        let offered = offered.iter();
        let offered = offered.map(|strength| (strength.key(), strength.name()));
        choices::view(offered, held)
    }

    fn equalizer_entry(&self) -> Value {
        let Some(held) = self.reported.preset else {
            return Value::Null;
        };
        let (key, name) = held.key_and_name();
        let offered = self.has().presets.iter();
        let offered = offered.map(|preset| (preset.key(), preset.name()));
        choices::view(offered, Held::Named { key, name })
    }

    fn bass_level_entry(&self) -> Value {
        let Some(bass) = self.reported.bass else {
            return Value::Null;
        };
        let step = BassStep::of_wire(bass.level);
        json!({ "value": step.map(BassStep::index), "max": BassStep::LAST })
    }

    fn switches_entry(&self) -> Value {
        let reported = &self.reported;
        let switches = [
            (Control::LowLatency, reported.low_latency),
            (Control::InEar, reported.in_ear),
            (Control::Bass, reported.bass.map(|bass| bass.on)),
        ];
        let mut entry = Map::new();
        for (control, on) in switches {
            if let Some(on) = on {
                entry.insert(control.word().to_string(), Value::Bool(on));
            }
        }
        Value::Object(entry)
    }

    fn about_entry(&self) -> Value {
        let firmware = self.reported.firmware.as_deref();
        let lines = firmware
            .map(|version| json!({ "key": FIRMWARE_KEY, "name": FIRMWARE_NAME, "value": version }));
        Value::Array(lines.into_iter().collect())
    }

    fn find_entry(&self) -> Value {
        let ringing = self.reported.ringing;
        match self.has().ring {
            Some(RingForm::Whole) => json!({ "each": false, "left": false, "right": false }),
            Some(RingForm::EachSide) => {
                json!({ "each": true, "left": ringing.left, "right": ringing.right })
            }
            None => Value::Null,
        }
    }
}
