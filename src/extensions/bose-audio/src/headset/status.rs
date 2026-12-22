use mars_ext_accessory::choices::by_wire;
use serde_json::Value;
use serde_json::json;

use super::Control;
use super::Headset;
use crate::choices;
use crate::model::Access;
use crate::readings::Band;
use crate::readings::BandLevel;
use crate::readings::Cnc;
use crate::readings::Slot;

const MINUTES_NEVER: u16 = 0;

impl Headset {
    #[must_use]
    pub(super) fn status(&self) -> Vec<Value> {
        let heard = &self.heard;
        let bands = self.read_only(Control::Eq(Band::Bass), Some(&heard.eq));
        let mode = self.read_only(Control::Mode, heard.mode);
        let cnc = self.read_only(Control::CncLevel, heard.cnc);
        let multipoint = self.read_only(Control::Multipoint, heard.multipoint);
        let self_voice = self.read_only(Control::SelfVoice, heard.self_voice);
        let auto_off = self.read_only(Control::AutoOff, heard.auto_off);
        let lines = [
            ("mode", "Mode", mode.map(mode_words)),
            (
                "cnc_level",
                "Noise cancellation level",
                cnc.and_then(cnc_words),
            ),
            (
                "eq",
                "Equalizer",
                bands.and_then(|bands| bands_words(bands)),
            ),
            (
                "multipoint",
                "Multipoint",
                multipoint.map(|held| on_or_off(held.on)),
            ),
            ("self_voice", "Self voice", self_voice.map(level_words)),
            ("auto_off", "Auto-off", auto_off.map(minutes_words)),
        ];
        let known = lines.into_iter().filter_map(|(key, name, value)| {
            Some(json!({"key": key, "name": name, "value": value?}))
        });
        known.collect()
    }

    fn read_only<T>(&self, control: Control, reading: Option<T>) -> Option<T> {
        reading.filter(|_| self.access(control) == Access::Read)
    }
}

fn on_or_off(on: bool) -> String {
    let word = if on { "On" } else { "Off" };
    word.to_string()
}

fn mode_words(mode: u8) -> String {
    let mut presets = Slot::always_there().into_iter();
    let preset = presets.find(|slot| slot.index == mode);
    preset.map_or_else(|| "Other".to_string(), |slot| slot.name)
}

fn level_words(level: u8) -> String {
    let choice = by_wire(choices::SELF_VOICE, level);
    choice.map_or("Other", |choice| choice.name).to_string()
}

fn minutes_words(minutes: u16) -> String {
    let wire = u8::try_from(minutes).ok();
    let choice = wire.and_then(|wire| by_wire(choices::AUTO_OFF_QC35, wire));
    match (choice, minutes) {
        (Some(choice), _) => choice.name.to_string(),
        (None, MINUTES_NEVER) => "Never".to_string(),
        (None, minutes) => format!("{minutes} minutes"),
    }
}

fn cnc_words(cnc: Cnc) -> Option<String> {
    let (level, most) = (u16::from(cnc.level()?), u16::from(cnc.most()?));
    Some(format!("{} of {}", level + 1, most + 1))
}

fn bands_words(bands: &[BandLevel]) -> Option<String> {
    let named = Band::ALL.map(|band| {
        let mut bands = bands.iter();
        let level = bands.find(|level| level.band == band.wire())?;
        let name = match band {
            Band::Bass => "Bass",
            Band::Mid => "Mid",
            Band::Treble => "Treble",
        };
        Some(match level.current {
            0 => format!("{name} 0"),
            boosted => format!("{name} {boosted:+}"),
        })
    });
    let named: Option<Vec<String>> = named.into_iter().collect();
    Some(named?.join(" · "))
}
