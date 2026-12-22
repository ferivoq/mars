pub(super) const RET: u8 = 1;
pub(super) const SET: u8 = 2;
pub(super) const NOTIFY: u8 = 3;

pub(super) const PROTOCOL_INFO: u8 = 0x00;
pub(super) const DEVICE_INFO: u8 = 0x04;
pub(super) const SUPPORT_FUNCTION: u8 = 0x06;
pub(super) const BATTERY_V1: u8 = 0x10;
pub(super) const CODEC_V2: u8 = 0x12;
pub(super) const CODEC_V1: u8 = 0x18;
pub(super) const BATTERY_V2: u8 = 0x22;
pub(super) const POWER_PARAM: u8 = 0x26;
pub(super) const VOICE_GUIDANCE_PARAM: u8 = 0x46;
pub(super) const EQ_CAPABILITY: u8 = 0x50;
pub(super) const EQ_PARAM: u8 = 0x56;
pub(super) const NOISE_PARAM: u8 = 0x66;
pub(super) const GENERAL_CAPABILITY: u8 = 0xd0;
pub(super) const GENERAL_PARAM: u8 = 0xd6;
pub(super) const AUDIO_PARAM: u8 = 0xe6;
pub(super) const SYSTEM_CAPABILITY: u8 = 0xf0;
pub(super) const SYSTEM_PARAM: u8 = 0xf6;
pub(super) const SYSTEM_EXT_PARAM: u8 = 0xfa;

pub(super) const FIXED_VALUE: u8 = 0x00;
pub(super) const MODEL_NAME: u8 = 0x01;
pub(super) const FIRMWARE: u8 = 0x02;
pub(super) const ENGLISH: u8 = 0x01;
pub(super) const CODEC_V2_AUDIO: u8 = 0x02;
pub(super) const BATTERY_WITH_THRESHOLD: u8 = 0x08;
pub(super) const POWER_AUTO_OFF_WEARING: u8 = 0x05;
pub(super) const VOICE_GUIDANCE_SETTING: u8 = 0x01;
pub(super) const VOICE_GUIDANCE_ON_OFF_V1: u8 = 0x01;
pub(super) const VOICE_GUIDANCE_VOLUME: u8 = 0x20;
pub(super) const EQ_PRESET_V1: u8 = 0x01;
pub(super) const EQ_PRESET_V2: u8 = 0x00;
pub(super) const EQ_MANUAL: u8 = 0xa0;
pub(super) const NOISE_AND_AMBIENT_V1: u8 = 0x02;
pub(super) const NOISE_AND_AMBIENT_V2: u8 = 0x17;
pub(super) const UPSCALING_V1: u8 = 0x02;
pub(super) const UPSCALING_V2: u8 = 0x01;
pub(super) const SYSTEM_PAUSE_ON_REMOVAL: u8 = 0x01;
pub(super) const SYSTEM_AUTO_OFF_V1: u8 = 0x04;
pub(super) const SYSTEM_SPEAK_TO_CHAT: u8 = 0x0c;
pub(super) const AUTO_OFF_ELEMENTS_V1: u8 = 0x01;
pub(super) const GENERAL_BOOLEAN_V1: u8 = 0x01;
pub(super) const GENERAL_BOOLEAN_V2: u8 = 0x00;

#[must_use]
pub(super) fn answers(id: u8, get: u8) -> bool {
    id == get + RET || id == get + NOTIFY
}
