use super::battery::Battery;
use super::battery::Cell;
use super::battery::Tws;
use super::modes::ModeLayout;
use super::modes::SoundModes;
use super::switch::Flag;

const FIRMWARE_BYTES: usize = 5;
const FIRMWARE_DOT_AT: usize = 2;
const SERIAL_BYTES: usize = 16;
const FIRMWARE_ABSENT_FILLS: [u8; 2] = [0x00, 0xff];
const FLAG_ON: u8 = 1;
const FLAG_OFF: u8 = 0;
const Q30_BYTES_AT_LEAST: usize = 60;
const Q30_PRESET_AT: usize = 2;
const Q30_MODES_AT: usize = 35;
const Q30_FIRMWARE_AT: usize = 39;
const Q30_SERIAL_AT: usize = 44;
const EARBUDS_BATTERY_AT: usize = 2;
const EARBUDS_FIRMWARE_AT: usize = 6;
const EARBUDS_SERIAL_AT: usize = 16;
const HEADPHONES_FIRMWARE_AT: usize = 2;
const HEADPHONES_SERIAL_AT: usize = 7;
const NOT_CHARGING: u8 = 0;
const LIBERTY_AIR_2_PRO_BYTES_AT_LEAST: usize = 84;

const LIFE_P3: Earbuds = Earbuds::header(122);
const P20I: Earbuds = Earbuds::header(73);
const P40I: Earbuds = Earbuds::header(143);
const SPACE_A40: Earbuds = Earbuds::header(131);
const SPACE_ONE: Headphones = Headphones {
    bytes_at_least: 92,
    charging_at: None,
};
const SPACE_Q45: Headphones = Headphones {
    bytes_at_least: 135,
    charging_at: None,
};
const Q20I: Headphones = Headphones {
    bytes_at_least: 39,
    charging_at: Some(1),
};
const LIBERTY_3_PRO: Earbuds = Earbuds {
    bytes_at_least: 140,
    modes: Some((ModeLayout::Liberty3Pro, 121)),
    case_at: Some(130),
    flags: &[
        (Flag::TouchTone, 127),
        (Flag::WearDetection, 128),
        (Flag::WearingTone, 136),
    ],
};
const LIBERTY_4_NC: Earbuds = Earbuds {
    bytes_at_least: 158,
    modes: Some((ModeLayout::Liberty4Nc, 126)),
    case_at: Some(139),
    flags: &[
        (Flag::TouchTone, 144),
        (Flag::WearDetection, 152),
        (Flag::WearingTone, 153),
    ],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StateLayout {
    LifeQ30,
    LifeP3,
    Liberty3Pro,
    Liberty4Nc,
    P20i,
    P40i,
    SpaceA40,
    SpaceOne,
    SpaceQ45,
    Q20i,
    LibertyAir2Pro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Settings {
    pub modes: SoundModes,
    pub equalizer: Option<u16>,
    flags: [Option<bool>; Flag::ALL.len()],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct About {
    pub firmware: [Option<String>; 2],
    pub serial: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reported {
    pub battery: Battery,
    pub about: About,
    pub settings: Option<Settings>,
}

struct Earbuds {
    bytes_at_least: usize,
    modes: Option<(ModeLayout, usize)>,
    case_at: Option<usize>,
    flags: &'static [(Flag, usize)],
}

struct Headphones {
    bytes_at_least: usize,
    charging_at: Option<usize>,
}

impl Settings {
    #[must_use]
    pub(super) fn flag(&self, flag: Flag) -> Option<bool> {
        self.flags[flag.index()]
    }

    pub(super) fn hold_flag(&mut self, flag: Flag, on: bool) {
        self.flags[flag.index()] = Some(on);
    }
}

impl StateLayout {
    #[must_use]
    pub(super) fn read(self, body: &[u8]) -> Option<Reported> {
        match self {
            StateLayout::LifeQ30 => life_q30(body),
            StateLayout::LifeP3 => LIFE_P3.read(body),
            StateLayout::Liberty3Pro => LIBERTY_3_PRO.read(body),
            StateLayout::Liberty4Nc => LIBERTY_4_NC.read(body),
            StateLayout::P20i => P20I.read(body),
            StateLayout::P40i => P40I.read(body),
            StateLayout::SpaceA40 => SPACE_A40.read(body),
            StateLayout::SpaceOne => SPACE_ONE.read(body),
            StateLayout::SpaceQ45 => SPACE_Q45.read(body),
            StateLayout::Q20i => Q20I.read(body),
            StateLayout::LibertyAir2Pro => liberty_air_2_pro(body),
        }
    }
}

fn life_q30(body: &[u8]) -> Option<Reported> {
    if body.len() < Q30_BYTES_AT_LEAST {
        return None;
    }
    let battery = Battery {
        single: Cell::read(body[0], body[1]),
        ..Battery::default()
    };
    let preset = u16::from_le_bytes([body[Q30_PRESET_AT], body[Q30_PRESET_AT + 1]]);
    let modes = SoundModes::read(ModeLayout::LifeQ30, &body[Q30_MODES_AT..])?;
    let firmware = firmware(&body[Q30_FIRMWARE_AT..Q30_SERIAL_AT]).ok()??;
    let serial = serial(&body[Q30_SERIAL_AT..Q30_SERIAL_AT + SERIAL_BYTES])?;
    Some(Reported {
        battery,
        about: About {
            firmware: [Some(firmware), None],
            serial: Some(serial),
        },
        settings: Some(Settings {
            modes,
            equalizer: Some(preset),
            flags: [None; Flag::ALL.len()],
        }),
    })
}

fn liberty_air_2_pro(body: &[u8]) -> Option<Reported> {
    if body.len() < LIBERTY_AIR_2_PRO_BYTES_AT_LEAST {
        return None;
    }
    Some(Reported {
        battery: pair_battery(body, None)?,
        about: About::default(),
        settings: None,
    })
}

fn pair_battery(body: &[u8], case: Option<u8>) -> Option<Battery> {
    let tws = Tws::read(&body[..EARBUDS_BATTERY_AT])?;
    let cells = &body[EARBUDS_BATTERY_AT..EARBUDS_FIRMWARE_AT];
    Some(Battery {
        left: Cell::read(cells[0], cells[2]),
        right: Cell::read(cells[1], cells[3]),
        case,
        tws: Some(tws),
        ..Battery::default()
    })
}

impl Headphones {
    fn read(&self, body: &[u8]) -> Option<Reported> {
        if body.len() < self.bytes_at_least {
            return None;
        }
        let charging = self.charging_at.map_or(NOT_CHARGING, |at| body[at]);
        let battery = Battery {
            single: Cell::read(body[0], charging),
            ..Battery::default()
        };
        let firmware = firmware(&body[HEADPHONES_FIRMWARE_AT..HEADPHONES_SERIAL_AT]).ok()??;
        let serial_end = HEADPHONES_SERIAL_AT + SERIAL_BYTES;
        let serial = serial(&body[HEADPHONES_SERIAL_AT..serial_end])?;
        Some(Reported {
            battery,
            about: About {
                firmware: [Some(firmware), None],
                serial: Some(serial),
            },
            settings: None,
        })
    }
}

impl Earbuds {
    const fn header(bytes_at_least: usize) -> Earbuds {
        Earbuds {
            bytes_at_least,
            modes: None,
            case_at: None,
            flags: &[],
        }
    }

    fn read(&self, body: &[u8]) -> Option<Reported> {
        if body.len() < self.bytes_at_least {
            return None;
        }
        let battery = pair_battery(body, self.case_at.map(|at| body[at]))?;
        let right_firmware_at = EARBUDS_FIRMWARE_AT + FIRMWARE_BYTES;
        let left = firmware(&body[EARBUDS_FIRMWARE_AT..right_firmware_at]).ok()?;
        let right = firmware(&body[right_firmware_at..EARBUDS_SERIAL_AT]).ok()?;
        if left.is_none() && right.is_none() {
            return None;
        }
        let serial = serial(&body[EARBUDS_SERIAL_AT..EARBUDS_SERIAL_AT + SERIAL_BYTES])?;
        Some(Reported {
            battery,
            about: About {
                firmware: [left, right],
                serial: Some(serial),
            },
            settings: self.settings(body),
        })
    }

    fn settings(&self, body: &[u8]) -> Option<Settings> {
        let (layout, at) = self.modes?;
        let modes = SoundModes::read(layout, &body[at..])?;
        let mut flags = [None; Flag::ALL.len()];
        for (flag, at) in self.flags {
            flags[flag.index()] = match body[*at] {
                FLAG_ON => Some(true),
                FLAG_OFF => Some(false),
                _ => None,
            };
        }
        Some(Settings {
            modes,
            equalizer: None,
            flags,
        })
    }
}

struct NotFirmware;

fn firmware(bytes: &[u8]) -> Result<Option<String>, NotFirmware> {
    let mut fills = FIRMWARE_ABSENT_FILLS.iter();
    if fills.any(|fill| bytes.iter().all(|byte| byte == fill)) {
        return Ok(None);
    }
    let shaped = bytes.iter().enumerate().all(|(at, byte)| {
        if at == FIRMWARE_DOT_AT {
            *byte == b'.'
        } else {
            byte.is_ascii_digit()
        }
    });
    let text = shaped.then(|| String::from_utf8_lossy(bytes).into_owned());
    text.map(Some).ok_or(NotFirmware)
}

fn serial(bytes: &[u8]) -> Option<String> {
    let shaped = bytes.iter().all(u8::is_ascii_alphanumeric);
    shaped.then(|| String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests;
