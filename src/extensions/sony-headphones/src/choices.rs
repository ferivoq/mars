use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;

pub(super) const CUSTOM: Held<'static> = Held::Named {
    key: "other",
    name: "Custom",
};

pub(super) const EQ_PRESETS: &[Choice<u8>] = &[
    Choice::new(0x00, "off", "Off"),
    Choice::new(0x10, "bright", "Bright"),
    Choice::new(0x11, "excited", "Excited"),
    Choice::new(0x12, "mellow", "Mellow"),
    Choice::new(0x13, "relaxed", "Relaxed"),
    Choice::new(0x14, "vocal", "Vocal"),
    Choice::new(0x15, "treble_boost", "Treble boost"),
    Choice::new(0x16, "bass_boost", "Bass boost"),
    Choice::new(0x17, "speech", "Speech"),
    Choice::new(0x30, "heavy", "Heavy"),
    Choice::new(0x31, "clear", "Clear"),
    Choice::new(0x32, "hard", "Hard"),
    Choice::new(0x33, "soft", "Soft"),
    Choice::new(0xa0, "manual", "Manual"),
    Choice::new(0xa1, "custom_1", "Custom 1"),
    Choice::new(0xa2, "custom_2", "Custom 2"),
];

pub(super) const AUTO_POWER_OFF: &[Choice<u8>] = &[
    Choice::new(0x11, "never", "Never"),
    Choice::new(0x10, "taken_off", "When taken off"),
    Choice::new(0x00, "5_min", "After 5 minutes"),
    Choice::new(0x04, "15_min", "After 15 minutes"),
    Choice::new(0x01, "30_min", "After 30 minutes"),
    Choice::new(0x02, "60_min", "After 1 hour"),
    Choice::new(0x03, "180_min", "After 3 hours"),
];

pub(super) const AUTO_POWER_OFF_V2: &[u8] = &[0x11, 0x10];

pub(super) const SENSITIVITIES: &[Choice<u8>] = &[
    Choice::new(0x00, "auto", "Auto"),
    Choice::new(0x01, "high", "High"),
    Choice::new(0x02, "low", "Low"),
];

pub(super) const TIMEOUTS: &[Choice<u8>] = &[
    Choice::new(0x00, "short", "Short"),
    Choice::new(0x01, "standard", "Standard"),
    Choice::new(0x02, "long", "Long"),
    Choice::new(0x03, "never", "Don't end automatically"),
];

pub(super) const CODECS: &[Choice<u8>] = &[
    Choice::new(0x01, "sbc", "SBC"),
    Choice::new(0x02, "aac", "AAC"),
    Choice::new(0x10, "ldac", "LDAC"),
    Choice::new(0x20, "aptx", "aptX"),
    Choice::new(0x21, "aptx_hd", "aptX HD"),
    Choice::new(0x30, "lc3", "LC3"),
];

#[must_use]
pub(super) fn offered(table: &[Choice<u8>], wires: &[u8]) -> Vec<Choice<u8>> {
    let known = table.iter().copied();
    known
        .filter(|choice| wires.contains(&choice.wire))
        .collect()
}
