use mars_ext_accessory::choices;
use mars_ext_accessory::choices::Choice;
use mars_ext_accessory::choices::Held;
use serde_json::Value;

pub(super) const ANR: &[Choice<u8>] = &[
    Choice::new(0, "off", "Off"),
    Choice::new(1, "mode_1", "Mode 1"),
    Choice::new(2, "mode_2", "Mode 2"),
    Choice::new(3, "mode_3", "Mode 3"),
];

pub(super) const SELF_VOICE: &[Choice<u8>] = &[
    Choice::new(0, "off", "Off"),
    Choice::new(3, "low", "Low"),
    Choice::new(2, "medium", "Medium"),
    Choice::new(1, "high", "High"),
];

pub(super) const AUTO_OFF_QC35: &[Choice<u8>] = &[
    Choice::new(0, "never", "Never"),
    Choice::new(5, "5", "5 minutes"),
    Choice::new(20, "20", "20 minutes"),
    Choice::new(40, "40", "40 minutes"),
    Choice::new(60, "60", "1 hour"),
    Choice::new(180, "180", "3 hours"),
];

pub(super) const BUTTONS: &[Choice<u8>] = &[
    Choice::new(0x10, "action", "Action button"),
    Choice::new(0x80, "shortcut", "Shortcut"),
];

pub(super) const ACTIONS: &[Choice<u8>] = &[
    Choice::new(14, "nothing", "Nothing"),
    Choice::new(1, "voice_assistant", "Voice assistant"),
    Choice::new(2, "noise_cancellation", "Noise cancellation"),
    Choice::new(3, "battery_level", "Battery level"),
    Choice::new(4, "play_pause", "Play or pause"),
    Choice::new(7, "wake_word", "Voice assistant wake word"),
    Choice::new(8, "switch_device", "Switch device"),
    Choice::new(9, "conversation_mode", "Conversation mode"),
    Choice::new(10, "next_track", "Next track"),
    Choice::new(11, "previous_track", "Previous track"),
    Choice::new(13, "wind_block", "Wind block"),
    Choice::new(16, "spotify", "Spotify"),
    Choice::new(17, "change_mode", "Change mode"),
    Choice::new(19, "spatial_audio", "Spatial audio"),
];

pub(super) const LANGUAGES: &[Choice<u8>] = &[
    Choice::new(0, "en_gb", "English (UK)"),
    Choice::new(1, "en_us", "English (US)"),
    Choice::new(2, "fr", "French"),
    Choice::new(3, "it", "Italian"),
    Choice::new(4, "de", "German"),
    Choice::new(5, "es_es", "Spanish (Spain)"),
    Choice::new(6, "es_mx", "Spanish (Mexico)"),
    Choice::new(7, "pt_br", "Portuguese (Brazil)"),
    Choice::new(8, "zh", "Mandarin"),
    Choice::new(9, "ko", "Korean"),
    Choice::new(10, "ru", "Russian"),
    Choice::new(11, "pl", "Polish"),
    Choice::new(12, "he", "Hebrew"),
    Choice::new(13, "tr", "Turkish"),
    Choice::new(14, "nl", "Dutch"),
    Choice::new(15, "ja", "Japanese"),
    Choice::new(16, "yue", "Cantonese"),
    Choice::new(17, "ar", "Arabic"),
    Choice::new(18, "sv", "Swedish"),
    Choice::new(19, "da", "Danish"),
    Choice::new(20, "nb", "Norwegian"),
    Choice::new(21, "fi", "Finnish"),
    Choice::new(22, "hi", "Hindi"),
];

#[must_use]
pub(super) fn view(table: &[Choice<u8>], offered: impl Fn(u8) -> bool, held: Option<u8>) -> Value {
    let listed = table.iter().filter(|choice| offered(choice.wire));
    let held = held.and_then(|wire| choices::by_wire(table, wire));
    let held = held.map_or(Held::Unnamed, |choice| choice.held());
    choices::view(listed.map(|choice| (choice.key, choice.name)), held)
}
