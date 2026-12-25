pub(crate) const QC45_MODE_TABLE: &str = concat!(
    "1f0107001f0203060202000000091f030301011f050301011f0607001f06032f000001000001517569657400",
    "00000000000000000000000000000000000000000000000000000000000100000000001f06032f0100020000",
    "014177617265000000000000000000000000000000000000000000000000000000000000010a000000001f06",
    "032f020000010000000000000000000000000000000000000000000000000000000000000000000000000009",
    "00000000001f06032f0300000100000000000000000000000000000000000000000000000000000000000000",
    "0000000000000900000000001f0606001f08030204031f010600",
);
pub(crate) const QC45_VERSION: &str = "00 01 03 05 31 2e 31 2e 30";
pub(crate) const QC35_VERSION: &str = "00 01 03 05 31 2e 30 2e 34";
pub(crate) const QC45_BATTERY: &str = "02 02 03 04 64 ff ff 00";
pub(crate) const QC35_BATTERY: &str = "02 02 03 01 46";
pub(crate) const ULTRA2_EARBUDS_BATTERY: &str =
    "02 02 03 10 3c ff ff 01 3c ff ff 02 3c ff ff 04 50 ff ff 03";
pub(crate) const QC45_MODE_AWARE: &str = "1f 03 03 01 01";
pub(crate) const QC45_MODE_PROCESSING: &str = "1f 03 07 00";
pub(crate) const QC45_MODE_CUSTOM: &str = "1f 03 03 01 02";
pub(crate) const QC35_NO_MODES: &str = "1f 03 04 01 03";
pub(crate) const QC35_ANR: &str = "01 06 03 02 01 0b";
pub(crate) const QC35_ANR_SET: &str = "01 06 03 02 03 0b";
pub(crate) const QC35_ANR_REFUSED: &str = "01 06 04 01 06";
pub(crate) const QC35_UNASKED: &str =
    "05 01 03 09 00 02 01 00 00 00 00 00 00 04 02 06 06 aa bb cc dd ee 01";
pub(crate) const BEACON: &str = "ff 55 02 00 ee 10";
pub(crate) const ULTRA2_PRODUCT: &str = "00 03 03 03 40 82 01";
pub(crate) const ULTRA2_FIRMWARE: &str = "00 05 03 0f 38 2e 32 2e 32 30 2b 67 33 34 63 66 30 32 39";
pub(crate) const ULTRA2_CNC: &str = "01 05 03 03 0b 00 03";
pub(crate) const ULTRA2_EQ: &str = "01 07 03 0c f6 0a 00 00 f6 0a fe 01 f6 0a fa 02";
pub(crate) const NC700_EQ: &str = "01 07 03 0c f6 0a 0a 00 f6 0a 00 01 f6 0a 00 02";
pub(crate) const NC700_EQ_TREBLE_UP: &str = "01 07 03 0c f6 0a 0a 00 f6 0a 00 01 f6 0a 01 02";
pub(crate) const ULTRA2_MULTIPOINT_ON: &str = "01 0a 03 01 07";
pub(crate) const ULTRA2_MULTIPOINT_OFF: &str = "01 0a 03 01 06";
pub(crate) const NC700_MULTIPOINT: &str = "01 0a 03 01 03";
pub(crate) const SELF_VOICE_MEDIUM: &str = "01 0b 03 03 01 02 0f";
pub(crate) const SELF_VOICE_LOW: &str = "01 0b 03 03 01 03 0f";
pub(crate) const NC700_CNC_OFF: &str = "01 05 03 03 0b 04 00";
pub(crate) const NC700_CNC_PRESET: &str = "01 05 03 03 0b 03 01";
pub(crate) const NC700_CNC_ON: &str = "01 05 03 03 0b 04 01";
pub(crate) const NC700_NOTIFICATIONS: &str = "09 02 03 04 00 05 02 37";
pub(crate) const NC700_SHORTCUT: &str = "01 09 03 0b 80 05 03 00 01 20 88 00 00 00 80";
pub(crate) const ULTRA2_SHORTCUT: &str = "01 09 03 07 80 09 0e 00 09 40 02";
pub(crate) const QC35_SHORTCUT: &str = "01 09 03 04 10 04 01 07";
pub(crate) const QC35_PROMPTS: &str = "01 03 03 05 a1 00 01 81 5e";
pub(crate) const ULTRA2_PROMPTS: &str = "01 03 03 07 41 00 00 81 02 00 00";
pub(crate) const NC700_AUTO_OFF: &str = "01 04 03 01 b4";
pub(crate) const FUNCTION_MISSING: &str = "02 02 04 01 04";

pub(crate) fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u32> = hex.chars().filter_map(|digit| digit.to_digit(16)).collect();
    let pairs = digits.chunks_exact(2);
    pairs
        .map(|pair| u8::try_from(pair[0] * 16 + pair[1]).expect("two hex digits"))
        .collect()
}

pub(crate) fn frames_in(hex: &str) -> Vec<crate::frame::Frame> {
    use mars_ext_accessory::Deframer;

    let mut frames = crate::frame::Frames::default();
    frames.received(&bytes(hex));
    frames
        .map(|message| match message {
            crate::frame::Message::Frame(frame) => frame,
            crate::frame::Message::NotBmap => panic!("{hex} is not BMAP"),
        })
        .collect()
}
