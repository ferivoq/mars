use super::frame::Command;

pub(super) const STATE: Command = [0x01, 0x01];
pub(super) const TWS_STATUS: Command = [0x01, 0x02];
pub(super) const BATTERY_LEVEL: Command = [0x01, 0x03];
pub(super) const BATTERY_CHARGING: Command = [0x01, 0x04];
pub(super) const SOUND_MODES_CHANGED: Command = [0x06, 0x01];
pub(super) const SET_WEAR_DETECTION: Command = [0x01, 0x81];
pub(super) const SET_TOUCH_TONE: Command = [0x01, 0x83];
pub(super) const SET_WEARING_TONE: Command = [0x01, 0x8c];
pub(super) const SET_EQUALIZER: Command = [0x02, 0x81];
pub(super) const SET_SOUND_MODES: Command = [0x06, 0x81];
