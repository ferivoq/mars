use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Held;
use serde_json::Value;

const BANDS: usize = 8;
const ROCK_ID: u16 = 0x11;
const ROCK: (&str, &str) = ("rock", "Rock");
const CUSTOM: (&str, &str) = ("other", "Custom");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Preset {
    pub id: u16,
    pub key: &'static str,
    pub name: &'static str,
    pub bands: [u8; BANDS],
}

pub(super) const PRESETS: &[Preset] = &[
    preset(
        0x00,
        "signature",
        "Soundcore Signature",
        [120, 120, 120, 120, 120, 120, 120, 120],
    ),
    preset(
        0x01,
        "acoustic",
        "Acoustic",
        [160, 130, 140, 140, 160, 160, 160, 140],
    ),
    preset(
        0x02,
        "bass_booster",
        "Bass booster",
        [160, 150, 130, 120, 120, 120, 120, 120],
    ),
    preset(
        0x03,
        "bass_reducer",
        "Bass reducer",
        [80, 90, 110, 120, 120, 120, 120, 120],
    ),
    preset(
        0x04,
        "classical",
        "Classical",
        [150, 150, 100, 100, 120, 140, 150, 160],
    ),
    preset(
        0x05,
        "podcast",
        "Podcast",
        [90, 140, 160, 160, 150, 140, 120, 100],
    ),
    preset(
        0x06,
        "dance",
        "Dance",
        [140, 90, 110, 130, 140, 140, 130, 90],
    ),
    preset(0x07, "deep", "Deep", [140, 130, 150, 150, 140, 100, 80, 70]),
    preset(
        0x08,
        "electronic",
        "Electronic",
        [150, 140, 100, 140, 130, 140, 150, 150],
    ),
    preset(
        0x09,
        "flat",
        "Flat",
        [100, 100, 110, 120, 120, 120, 100, 100],
    ),
    preset(
        0x0a,
        "hip_hop",
        "Hip-hop",
        [140, 150, 110, 110, 140, 110, 140, 150],
    ),
    preset(
        0x0b,
        "jazz",
        "Jazz",
        [140, 140, 100, 100, 120, 140, 150, 160],
    ),
    preset(
        0x0c,
        "latin",
        "Latin",
        [120, 120, 100, 100, 100, 120, 150, 170],
    ),
    preset(
        0x0d,
        "lounge",
        "Lounge",
        [110, 140, 160, 150, 120, 100, 140, 130],
    ),
    preset(
        0x0e,
        "piano",
        "Piano",
        [120, 150, 150, 140, 160, 170, 150, 160],
    ),
    preset(0x0f, "pop", "Pop", [110, 130, 150, 150, 130, 110, 100, 90]),
    preset(
        0x10,
        "r_and_b",
        "R&B",
        [180, 140, 100, 100, 140, 150, 150, 160],
    ),
    preset(
        0x12,
        "small_speakers",
        "Small speakers",
        [160, 150, 130, 120, 100, 90, 80, 80],
    ),
    preset(
        0x13,
        "spoken_word",
        "Spoken word",
        [90, 100, 130, 140, 140, 130, 120, 90],
    ),
    preset(
        0x14,
        "treble_booster",
        "Treble booster",
        [100, 100, 100, 110, 130, 140, 140, 160],
    ),
    preset(
        0x15,
        "treble_reducer",
        "Treble reducer",
        [120, 120, 120, 100, 90, 80, 80, 60],
    ),
];

const fn preset(id: u16, key: &'static str, name: &'static str, bands: [u8; BANDS]) -> Preset {
    Preset {
        id,
        key,
        name,
        bands,
    }
}

impl Preset {
    #[must_use]
    pub(super) fn by_key(key: &str) -> Option<Preset> {
        let mut presets = PRESETS.iter().copied();
        presets.find(|preset| preset.key == key)
    }

    #[must_use]
    pub(super) fn body(self) -> Vec<u8> {
        let mut body = self.id.to_le_bytes().to_vec();
        body.extend_from_slice(&self.bands);
        body
    }
}

pub(super) fn keys() -> impl Iterator<Item = &'static str> {
    PRESETS.iter().map(|preset| preset.key)
}

#[must_use]
pub(super) fn view(held: u16) -> Value {
    let offered = PRESETS.iter().map(|preset| (preset.key, preset.name));
    choices::view(offered, held_as(held))
}

fn held_as(id: u16) -> Held<'static> {
    let mut presets = PRESETS.iter();
    let (key, name) = match presets.find(|preset| preset.id == id) {
        Some(preset) => (preset.key, preset.name),
        None if id == ROCK_ID => ROCK,
        None => CUSTOM,
    };
    Held::Named { key, name }
}

#[cfg(test)]
mod tests;
