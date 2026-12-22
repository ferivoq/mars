pub(crate) const ASK_DEVICE_INFO: &str = "55 60 01 06 c0 00 00 01 91 1f";
pub(crate) const ASK_BATTERY: &str = "55 60 01 07 c0 00 00 01 ac df";
pub(crate) const ASK_NOISE: &str = "55 60 01 1e c0 00 00 01 b1 1d";
pub(crate) const ASK_LOW_LATENCY: &str = "55 60 01 41 c0 00 00 01 25 10";
pub(crate) const ASK_CODEC: &str = "55 60 01 29 c0 00 00 01 44 d9";
pub(crate) const EAR3_BATTERY_BUDS: &str = "55 60 01 07 40 05 00 01 02 02 3c 03 3c b2 a0";
pub(crate) const EAR3_BATTERY_ALL: &str = "55 60 01 07 40 07 00 01 03 02 3c 03 3c 04 50 c7 2e";
pub(crate) const EAR3_BATTERY_RIGHT: &str = "55 60 01 07 40 03 00 01 01 03 3c 48 cb";
pub(crate) const EAR3_BATTERY_PUSH: &str = "55 60 01 01 e0 07 00 00 03 02 3c 03 3c 04 50 0c e8";
pub(crate) const CMF_BUDS2_BATTERY_PUSH: &str =
    "55 20 01 01 e0 07 00 00 03 02 64 03 64 04 55 2d 75";
pub(crate) const HEADPHONE_PRO_BATTERY: &str = "55 60 01 07 40 03 00 01 01 06 0f 0b 8e";
pub(crate) const HEADPHONE_PRO_BATTERY_PUSH: &str = "55 00 03 01 e0 03 00 00 01 06 0f";
pub(crate) const HEADPHONE_PRO_UNKNOWN: &str = "55 60 06 09 7c 03 00 ff 00 04 00 71 7d";
pub(crate) const NOISE_TRANSPARENCY_LAST_ADAPTIVE: &str =
    "55 60 01 1e 40 06 00 01 01 07 00 02 04 00 cc ba";
pub(crate) const NOISE_HIGH: &str = "55 60 01 1e 40 06 00 01 01 01 00 02 01 00 47 ea";
pub(crate) const NOISE_ADAPTIVE: &str = "55 60 01 1e 40 06 00 01 01 04 00 02 04 00 88 ba";
pub(crate) const NOISE_OFF_LAST_HIGH: &str = "55 60 01 1e 40 06 00 01 01 05 00 02 01 00 b6 2a";
pub(crate) const EAR3_NOISE_PUSH_OFF: &str = "55 60 01 03 e0 03 00 00 01 05 00 eb 7f";
pub(crate) const CMF_BUDS2_NOISE_PUSH_ADAPTIVE: &str =
    "55 20 01 03 e0 06 00 00 01 04 00 02 04 00 0f 54";
pub(crate) const SET_NOISE_OFF: &str = "55 60 01 0f f0 03 00 01 01 05 00 fb 17";
pub(crate) const SET_NOISE_TRANSPARENCY: &str = "55 60 01 0f f0 03 00 01 01 07 00 fa 77";
pub(crate) const SET_NOISE_LOW: &str = "55 60 01 0f f0 03 00 01 01 03 00 f8 b7";
pub(crate) const SET_NOISE_MID: &str = "55 60 01 0f f0 03 00 01 01 02 00 f9 27";
pub(crate) const SET_NOISE_HIGH: &str = "55 60 01 0f f0 03 00 01 01 01 00 f9 d7";
pub(crate) const SET_NOISE_ADAPTIVE: &str = "55 60 01 0f f0 03 00 01 01 04 00 fa 87";
pub(crate) const NOISE_ACK: &str = "55 60 01 0f 70 01 00 01 00 9e 13";
pub(crate) const SET_LATENCY_ON: &str = "55 60 01 40 f0 01 00 01 01 50 32";
pub(crate) const SET_LATENCY_OFF: &str = "55 60 01 40 f0 01 00 01 02 10 33";
pub(crate) const EAR3_LATENCY_ACK: &str = "55 60 01 40 70 00 00 01 3e 10";
pub(crate) const CMF_BUDS2_LATENCY_ACK: &str = "55 60 01 40 70 01 00 01 01 51 ec";
pub(crate) const CMF_BUDS2_LATENCY_UNASKED: &str = "55 20 01 41 40 01 00 00 01 15 99";
pub(crate) const LATENCY_ON: &str = "55 60 01 41 40 01 00 01 01 10 39";
pub(crate) const LATENCY_OFF: &str = "55 60 01 41 40 01 00 01 02 50 38";
pub(crate) const CODEC_FLAG: &str = "55 60 01 29 40 01 00 01 00 d9 11";
pub(crate) const EAR3_CASE_EVENT: &str = "55 60 01 02 e0 07 00 00 03 02 81 03 84 04 01 25 2e";

pub(crate) const GADGETBRIDGE_SET_ELECTRONIC: &str = "55 60 01 1d f0 02 00 14 02 00 eb cd";
pub(crate) const GADGETBRIDGE_SET_BASS_ON: &str = "55 60 01 51 f0 02 00 70 01 04 26 e5";

pub(crate) const BUILT_DEVICE_INFO: &str = "55 60 01 06 40 23 00 01 09 32 2c 32 2c 31 2e 30 2e 31 2e \
    36 38 0a 32 2c 34 2c 30 30 30 30 30 30 30 30 30 30 30 30 30 30 30 30 0a 9f 86";
pub(crate) const BUILT_IN_EAR_ON: &str = "55 60 01 0e 40 03 00 01 01 01 01 48 10";
pub(crate) const BUILT_IN_EAR_OFF: &str = "55 60 01 0e 40 03 00 01 01 01 00 89 d0";
pub(crate) const BUILT_PRESET_CLASSICAL: &str = "55 60 01 50 40 01 00 01 05 12 bb";
pub(crate) const BUILT_PRESET_ZERO: &str = "55 60 01 50 40 01 00 01 00 d2 b8";
pub(crate) const BUILT_BASS_OFF_FIRST_STEP: &str = "55 60 01 4e 40 02 00 01 00 02 03 9d";
pub(crate) const BUILT_BASS_ON_THIRD_STEP: &str = "55 60 01 4e 40 02 00 01 01 06 03 ce";
pub(crate) const BUILT_FIRMWARE: &str = "55 60 01 42 40 08 00 01 31 2e 30 2e 31 2e 36 38 67 90";
pub(crate) const BUILT_PRESET_ACK: &str = "55 60 01 1d 70 00 00 01 d3 dd";
pub(crate) const BUILT_BATTERY_LEFT_CHARGING: &str = "55 60 01 07 40 05 00 01 02 02 bc 03 3c b3 48";
pub(crate) const BUILT_LATENCY_NEVER_SET: &str = "55 60 01 41 40 01 00 01 00 d1 f9";
pub(crate) const BUILT_ASK_RING: &str = "55 60 01 02 c0 00 00 01 60 df";
pub(crate) const BUILT_SET_DIRAC: &str = "55 60 01 1d f0 02 00 01 07 00 f9 59";
pub(crate) const BUILT_RING_LEFT_ON: &str = "55 60 01 02 40 05 00 01 02 02 01 03 00 33 6d";
pub(crate) const BUILT_RING_BOTH_OFF: &str = "55 60 01 02 40 05 00 01 02 02 00 03 00 62 ad";
pub(crate) const BUILT_RING_SINGLE_ON: &str = "55 60 01 02 40 03 00 01 01 06 01 4a 75";
pub(crate) const BUILT_RING_UNFIT: &str = "55 60 01 02 40 03 00 01 02 02 01 b8 b5";
pub(crate) const BUILT_PRESET_DIRAC: &str = "55 60 01 50 40 01 00 01 07 93 7a";
pub(crate) const BUILT_PRESET_CUSTOM: &str = "55 60 01 50 40 01 00 01 06 52 ba";
pub(crate) const BUILT_PRESET_UNKNOWN: &str = "55 60 01 50 40 01 00 01 09 12 be";
pub(crate) const BUILT_NOISE_OFF_AS_ZERO: &str = "55 60 01 1e 40 06 00 01 01 00 00 02 03 00 7b 4a";
pub(crate) const BUILT_NOISE_TRANSPARENCY_AS_FE: &str = "55 60 01 1e 40 03 00 01 01 fe 00 c9 2c";
pub(crate) const BUILT_NOISE_MID: &str = "55 60 01 1e 40 06 00 01 01 02 00 02 02 00 03 1a";
pub(crate) const BUILT_BATTERY_PUSH_BIT_15_CLEAR: &str = "55 60 01 01 60 03 00 00 01 02 32 68 8b";
pub(crate) const BUILT_BATTERY_NOT_OK: &str = "55 65 01 07 40 03 00 01 01 02 32 d8 8f";

pub(crate) fn bytes(hex: &str) -> Vec<u8> {
    let pairs = hex.split_whitespace();
    pairs
        .map(|pair| u8::from_str_radix(pair, 16).expect("two hex digits"))
        .collect()
}
